import { type ChildProcess, spawn } from "node:child_process"
import { chmodSync, existsSync, mkdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs"
import http from "node:http"
import { createRequire } from "node:module"
import net from "node:net"
import path from "node:path"
import { Effect } from "effect"
import { afterEach, describe, expect, it, vi } from "vitest"
import { WebSocketServer } from "ws"
import { ensureDaemon, runningVersion, startedFrom, stopDaemon } from "../src/main/daemon.ts"
import type { Newer } from "../src/main/version.ts"
import { builtAt, scratch, script, serving } from "./fakeDaemon.ts"

describe("hearing the running daemon's version", () => {
  const closing: (() => void)[] = []

  afterEach(() => {
    for (const close of closing.splice(0)) close()
  })

  const listening = async (server: net.Server) => {
    const { socket } = scratch()
    await new Promise<void>((resolve) => server.listen(socket, resolve))
    closing.push(() => server.close())
    return socket
  }

  const upgrading = (headers: readonly string[]) => {
    const server = http.createServer()
    new WebSocketServer({ server }).on("headers", (sent) => sent.push(...headers))
    return listening(server)
  }

  const heard = (socket: string, milliseconds?: number) => Effect.runPromise(runningVersion(socket, milliseconds))

  it("hears the version it says", async () => {
    expect(await heard(await upgrading(["x-mozaic-version:  0.2.0-rc.1+abc "]))).toEqual({
      kind: "said",
      text: "0.2.0-rc.1+abc",
    })
  })

  it("knows an older daemon by its silence", async () => {
    expect(await heard(await upgrading([]))).toEqual({ kind: "silent" })
  })

  it("hangs up once it has heard", async () => {
    const server = http.createServer()
    const hungUp = vi.fn()
    new WebSocketServer({ server }).on("connection", (window) => window.once("close", hungUp))
    await heard(await listening(server))
    await expect.poll(() => hungUp).toHaveBeenCalledTimes(1)
  })

  it("can't tell when the daemon closes, doesn't upgrade, or isn't there", async () => {
    const unknown = { kind: "unknown" }
    expect(await heard(await listening(net.createServer((client) => client.destroy())))).toEqual(unknown)
    expect(await heard(await listening(http.createServer((_, response) => response.end("hello"))))).toEqual(unknown)
    expect(await heard(scratch().socket)).toEqual(unknown)
  })

  it("can't tell when the daemon never replies", async () => {
    const clients: net.Socket[] = []
    const socket = await listening(net.createServer((client) => clients.push(client)))
    expect(await heard(socket, 50)).toEqual({ kind: "unknown" })
    for (const client of clients) client.destroy()
  })
})

describe("an installed window and the daemon it finds", () => {
  const SDK = "Contents/Resources/sdk/target/release/mozaicd"
  const WS = createRequire(import.meta.url).resolve("ws")
  const daemons: ChildProcess[] = []

  afterEach(() => {
    for (const daemon of daemons.splice(0)) daemon.kill("SIGKILL")
  })

  const startedAs = async (program: string, socket: string, version: string | null, cwd = "/") => {
    const file = path.resolve(cwd, program)
    mkdirSync(path.dirname(file), { recursive: true })
    symlinkSync(process.execPath, file)
    const says = version === null ? "" : `sent.push(${JSON.stringify(`x-mozaic-version: ${version}`)})`
    const daemon = spawn(
      program,
      [
        "-e",
        `const server = require("http").createServer(); new (require(${JSON.stringify(WS)}).WebSocketServer)({ server }).on("headers", (sent) => { ${says} }); server.listen(${JSON.stringify(socket)}, () => console.log("listening")); process.on("SIGTERM", () => { require("fs").rmSync(${JSON.stringify(socket)}); process.exit() })`,
      ],
      { cwd, stdio: ["ignore", "pipe", "inherit"] },
    )
    daemons.push(daemon)
    await new Promise((resolve) => daemon.stdout?.once("data", resolve))
    return daemon
  }

  const opening = async (
    own: string,
    running: string | null,
    { from = "app", claudes = "exit 0", built = -60 } = {},
  ) => {
    const { dir, socket, log } = scratch()
    const program = path.join(dir, from === "app" ? "Old.app" : "checkout", SDK)
    const old = await startedAs(program, socket, running)
    const binary = script(dir, `echo "started"\n${serving(socket)}`)
    builtAt(binary, built)
    const mozaic = path.join(dir, "mozaic")
    writeFileSync(mozaic, `#!/bin/sh\necho "$1 $MOZAIC_SOCKET $MOZAIC_CONFIG_DIR" > "${dir}/claudes"\n${claudes}\n`)
    chmodSync(mozaic, 0o755)
    const restart = vi.fn(() => false)
    const newer = vi.fn((_: Newer) => false)
    const open = (limits = {}) =>
      Effect.runPromise(
        ensureDaemon(
          {
            socket,
            log,
            binary,
            env: { ...process.env, MOZAIC_SOCKET: socket, MOZAIC_CONFIG_DIR: "/own" },
            version: own,
          },
          { restart: Effect.sync(restart), newer: (found) => Effect.sync(() => newer(found)) },
          limits,
        ),
      )
    return {
      old,
      program,
      restart,
      newer,
      open,
      socket,
      replaced: () => existsSync(log) && readFileSync(log, "utf8") === "started\n",
      asked: () => (existsSync(`${dir}/claudes`) ? readFileSync(`${dir}/claudes`, "utf8").trim() : null),
      stop: () => Effect.runPromise(stopDaemon({ socket })),
    }
  }

  const ended = (daemon: ChildProcess) => daemon.exitCode !== null || daemon.signalCode !== null

  it.each(["0.1.9", null])(
    "replaces an app's older daemon that says %j with no dialog when it is quiet",
    async (said) => {
      const found = await opening("0.2.0", said)
      expect(await found.open()).toBe("ready")
      expect(found.replaced()).toBe(true)
      await expect.poll(() => ended(found.old)).toBe(true)
      await found.stop()
      expect(found.asked()).toBe(`claudes ${found.socket} /own`)
      expect(found.restart).not.toHaveBeenCalled()
    },
    15_000,
  )

  it.each([
    ["a Claude is busy", "exit 1", {}],
    ["asking fails", "exit 2", {}],
    ["asking hangs", "exec sleep 20", { quietMs: 200 }],
  ])("asks before it replaces an app's older daemon when %s", async (_, claudes, limits) => {
    const found = await opening("0.2.0", "0.1.9", { claudes })
    expect(await found.open(limits)).toBe("ready")
    expect(found.restart).toHaveBeenCalledTimes(1)
    expect(found.replaced()).toBe(false)
    expect(ended(found.old)).toBe(false)
  })

  it("asks about a checkout's older daemon, quiet or not, and replaces it when told to", async () => {
    const found = await opening("0.2.0", "0.1.9", { from: "checkout" })
    found.restart.mockReturnValue(true)
    expect(await found.open()).toBe("ready")
    await found.stop()
    expect(found.asked()).toBeNull()
    expect(found.restart).toHaveBeenCalledTimes(1)
    expect(found.replaced()).toBe(true)
  }, 15_000)

  it.each([
    [false, "quit"],
    [true, "ready"],
  ])("never stops a newer daemon, and told %j to open anyway it is to %s", async (anyway, outcome) => {
    const found = await opening("0.2.0+aaa", "0.3.0+bbb", { built: 60 })
    found.newer.mockReturnValue(anyway)
    expect(await found.open()).toBe(outcome)
    expect(found.newer).toHaveBeenCalledExactlyOnceWith({ own: "0.2.0", running: "0.3.0", from: "app" })
    expect(found.restart).not.toHaveBeenCalled()
    expect(found.replaced()).toBe(false)
    expect(ended(found.old)).toBe(false)
  })

  it("asks about a rebuilt daemon of the same version, as today", async () => {
    const found = await opening("0.2.0+aaa", "0.2.0+bbb", { built: 60 })
    expect(await found.open()).toBe("ready")
    expect(found.restart).toHaveBeenCalledTimes(1)
    expect(found.asked()).toBeNull()
  })

  it("says so when it can't read the version, then looks at the build", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {})
    const found = await opening("0.2.0", "banana", { built: 60 })
    await found.open()
    expect(error).toHaveBeenCalledExactlyOnceWith(`mozaic: the daemon's version "banana" isn't one Mozaic can read`)
    expect(found.restart).toHaveBeenCalledTimes(1)
    error.mockRestore()
  })

  it("looks again when another daemon took the place of the one it asked about", async () => {
    const found = await opening("0.2.0", "0.1.9", { from: "checkout" })
    found.newer.mockReturnValue(true)
    let other: ChildProcess | undefined
    const swapped = Effect.promise(async () => {
      found.old.kill("SIGKILL")
      await expect.poll(() => ended(found.old)).toBe(true)
      rmSync(found.socket)
      other = await startedAs(path.join(path.dirname(found.socket), "New.app", SDK), found.socket, "0.3.0")
      return true
    })
    const outcome = await Effect.runPromise(
      ensureDaemon(
        {
          socket: found.socket,
          log: "/nonexistent/log",
          binary: "/nonexistent/mozaicd",
          env: process.env,
          version: "0.2.0",
        },
        { restart: swapped, newer: (running) => Effect.sync(() => found.newer(running)) },
      ),
    )
    expect(outcome).toBe("ready")
    expect(found.newer).toHaveBeenCalledTimes(1)
    expect(other && ended(other)).toBe(false)
  }, 15_000)

  it("tells an app's daemon by the path it was started by, also once the app is gone", async () => {
    const { dir, socket } = scratch()
    const app = path.join(dir, "Some Folder/Mozaic.app")
    const daemon = await startedAs(path.join(app, SDK), socket, null)
    expect(await Effect.runPromise(startedFrom(daemon.pid ?? 0))).toBe("app")
    rmSync(app, { recursive: true })
    expect(await Effect.runPromise(startedFrom(daemon.pid ?? 0))).toBe("app")
  })

  it("takes a daemon started by a path that isn't whole as from elsewhere", async () => {
    const { dir, socket } = scratch()
    const daemon = await startedAs(path.join("Mozaic.app", SDK), socket, null, dir)
    expect(await Effect.runPromise(startedFrom(daemon.pid ?? 0))).toBe("elsewhere")
  })

  it("takes any other daemon, or none, as from elsewhere", async () => {
    const { dir, socket } = scratch()
    const daemon = await startedAs(path.join(dir, "target/release/mozaicd"), socket, null)
    expect(await Effect.runPromise(startedFrom(daemon.pid ?? 0))).toBe("elsewhere")
    daemon.kill("SIGKILL")
    await expect.poll(() => ended(daemon)).toBe(true)
    expect(await Effect.runPromise(startedFrom(daemon.pid ?? 0))).toBe("elsewhere")
  })
})
