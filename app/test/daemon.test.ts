import { type ChildProcess, spawn } from "node:child_process"
import { chmodSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import net from "node:net"
import path from "node:path"
import { Effect } from "effect"
import { describe, expect, it, vi } from "vitest"
import { ensureDaemon, place, reconnectWhenBack, stopDaemon } from "../src/main/daemon.ts"
import { resolveFolders } from "../src/main/identity.ts"
import { builtAt, scratch, script, serving } from "./fakeDaemon.ts"

const { env } = process

const answerOnce = (socket: string) =>
  `const server = require("net").createServer((client) => { client.destroy(); server.close() }); server.listen(${JSON.stringify(socket)}); setTimeout(() => process.exit(), 10000).unref()`

const running = (socket: string, onTerm: string) =>
  new Promise<ChildProcess>((resolve) => {
    const daemon = spawn(
      process.execPath,
      [
        "-e",
        `const fs = require("fs"); const socket = ${JSON.stringify(socket)}; const server = require("net").createServer((client) => client.destroy()).listen(socket, () => console.log("listening")); process.on("SIGTERM", () => { ${onTerm} })`,
      ],
      { stdio: ["ignore", "pipe", "inherit"] },
    )
    daemon.stdout?.once("data", () => resolve(daemon))
  })

const asking = (answer: boolean) => {
  const asked = { times: 0 }
  const restart = Effect.sync(() => {
    asked.times += 1
    return answer
  })
  return { asked, asks: { restart } }
}

describe("starting the daemon", () => {
  it("starts nothing when a daemon already answers", async () => {
    const { socket, log } = scratch()
    const server = net.createServer((client) => client.destroy()).listen(socket)
    await Effect.runPromise(ensureDaemon({ socket, log, env, binary: "/nonexistent/mozaicd" }))
    server.close()
  })

  it("starts the daemon detached, waits for it to answer, and keeps its output in the log", async () => {
    const { dir, socket, log } = scratch()
    const binary = script(dir, `echo "fake mozaicd started"\nexec "${process.execPath}" -e '${answerOnce(socket)}'`)
    await Effect.runPromise(ensureDaemon({ socket, log, env, binary }))
    expect(readFileSync(log, "utf8")).toBe("fake mozaicd started\n")
  }, 15_000)

  it("doesn't ask about a daemon that started after its binary was built", async () => {
    const { dir, socket, log } = scratch()
    const binary = script(dir, "exit 1")
    builtAt(binary, -60)
    const server = net.createServer((client) => client.destroy()).listen(socket)
    const { asked, asks } = asking(false)
    await Effect.runPromise(ensureDaemon({ socket, log, env, binary }, asks))
    server.close()
    expect(asked.times).toBe(0)
  })

  it("asks about a daemon older than its binary and keeps it when told to", async () => {
    const { dir, socket, log } = scratch()
    const binary = script(dir, "exit 1")
    builtAt(binary, 60)
    const server = net.createServer((client) => client.destroy()).listen(socket)
    const { asked, asks } = asking(false)
    await Effect.runPromise(ensureDaemon({ socket, log, env, binary }, asks))
    server.close()
    expect(asked.times).toBe(1)
  })

  it("starts the rebuilt daemon only once the old one has exited, not when its socket goes", async () => {
    const { dir, socket, log } = scratch()
    const old = await running(
      socket,
      "server.close(); fs.rmSync(socket, { force: true }); setTimeout(() => process.exit(), 300)",
    )
    const binary = script(
      dir,
      `if kill -0 ${old.pid} 2>/dev/null; then echo "the old one was still running"; else echo "the old one had exited"; fi\nexec "${process.execPath}" -e '${answerOnce(socket)}'`,
    )
    builtAt(binary, 60)
    const { asked, asks } = asking(true)
    await Effect.runPromise(ensureDaemon({ socket, log, env, binary }, asks))
    expect(asked.times).toBe(1)
    expect(readFileSync(log, "utf8")).toBe("the old one had exited\n")
  }, 15_000)

  it("names the old daemon when it won't stop", async () => {
    const { dir, socket, log } = scratch()
    const old = await running(socket, "")
    const binary = script(dir, "exit 1")
    builtAt(binary, 60)
    const error = await Effect.runPromise(
      Effect.flip(ensureDaemon({ socket, log, env, binary }, asking(true).asks, { stop: 2 })),
    )
    old.kill("SIGKILL")
    expect(error.message).toBe(`mozaicd (process ${old.pid}) didn't stop, so the rebuilt one wasn't started.`)
  })

  it("starts the release daemon when the setting is debug then release and the daemon isn't running", async () => {
    const { dir, socket, log } = scratch()
    const debug = script(dir, 'echo "debug started"\nexit 1')
    const release = path.join(dir, "release-mozaicd")
    writeFileSync(release, `#!/bin/sh\necho "release started"\nexec "${process.execPath}" -e '${answerOnce(socket)}'\n`)
    chmodSync(release, 0o755)
    await Effect.runPromise(
      ensureDaemon({ socket, log, env, binary: debug, faster: { release, build: () => "debug-then-release" } }),
    )
    expect(readFileSync(log, "utf8")).toBe("release started\n")
  }, 15_000)

  it("keeps a running daemon when release finishes building under debug then release, and asks under release", async () => {
    const { dir, socket, log } = scratch()
    const debug = script(dir, "exit 1")
    builtAt(debug, -60)
    const release = path.join(dir, "release-mozaicd")
    writeFileSync(release, "#!/bin/sh\nexit 1\n")
    builtAt(release, 60)
    const server = net.createServer((client) => client.destroy()).listen(socket)
    const waiting = asking(false)
    await Effect.runPromise(
      ensureDaemon(
        { socket, log, env, binary: debug, faster: { release, build: () => "debug-then-release" } },
        waiting.asks,
      ),
    )
    const wanted = asking(false)
    await Effect.runPromise(
      ensureDaemon({ socket, log, env, binary: debug, faster: { release, build: () => "release" } }, wanted.asks),
    )
    server.close()
    expect(waiting.asked.times).toBe(0)
    expect(wanted.asked.times).toBe(1)
  })

  it("names the binary it couldn't start", async () => {
    const { socket, log } = scratch()
    const missing = { socket, log, env, binary: "/nonexistent/mozaicd" }
    const error = await Effect.runPromise(Effect.flip(ensureDaemon(missing)))
    expect(error.message).toMatch(/^couldn't start mozaicd \(\/nonexistent\/mozaicd\): .*ENOENT/)
  })

  it("points to the log when the daemon never answers", async () => {
    const { dir, socket, log } = scratch()
    const binary = script(dir, "exit 1")
    const error = await Effect.runPromise(
      Effect.flip(ensureDaemon({ socket, log, env, binary }, undefined, { start: 2 })),
    )
    expect(error.message).toBe(`mozaicd (${binary}) didn't start answering. Its log is ${log}.`)
  })

  it("waits for a daemon something else is starting, then checks it like one it found running", async () => {
    const { dir, socket, log } = scratch()
    const binary = script(dir, 'echo "refused"\nexit 75')
    builtAt(binary, 60)
    const server = net.createServer((client) => client.destroy())
    setTimeout(() => server.listen(socket), 600)
    const { asked, asks } = asking(false)
    await Effect.runPromise(ensureDaemon({ socket, log, env, binary }, asks, { againMs: 60_000 }))
    server.close()
    expect(asked.times).toBe(1)
    expect(readFileSync(log, "utf8")).toBe("refused\n")
  }, 15_000)

  it("starts one again when the daemon that refused it was stopping", async () => {
    const { dir, socket, log } = scratch()
    const held = path.join(dir, "held")
    writeFileSync(held, "")
    const binary = script(dir, `if [ -e "${held}" ]; then exit 75; fi\necho "started"\n${serving(socket)}`)
    builtAt(binary, 60)
    setTimeout(() => rmSync(held), 300)
    const { asked, asks } = asking(false)
    await Effect.runPromise(ensureDaemon({ socket, log, env, binary }, asks, { againMs: 100 }))
    await Effect.runPromise(stopDaemon({ socket }))
    expect(asked.times).toBe(0)
    expect(readFileSync(log, "utf8")).toBe("started\n")
  }, 15_000)

  it("gives up at the limit when it is refused and nothing ever answers", async () => {
    const { dir, socket, log } = scratch()
    const binary = script(dir, "exit 75")
    const error = await Effect.runPromise(
      Effect.flip(ensureDaemon({ socket, log, env, binary }, undefined, { start: 10, againMs: 100 })),
    )
    expect(error.message).toBe(`mozaicd (${binary}) didn't start answering. Its log is ${log}.`)
  })

  it.each([
    ["exits", "exit 1"],
    ["is killed", "kill -KILL $$"],
  ])("fails at once when its daemon %s", async (_, body) => {
    const { dir, socket, log } = scratch()
    const binary = script(dir, `echo "tried"\n${body}`)
    const error = await Effect.runPromise(
      Effect.flip(ensureDaemon({ socket, log, env, binary }, undefined, { start: 2400, againMs: 100 })),
    )
    expect(error.message).toBe(`mozaicd (${binary}) didn't start answering. Its log is ${log}.`)
    expect(readFileSync(log, "utf8")).toBe("tried\n")
  })

  it("looks once more when its daemon exits, in case another answers by then", async () => {
    const { dir, socket, log } = scratch()
    const other = path.join(dir, "other.sock")
    const server = net.createServer((client) => client.destroy())
    await new Promise<void>((resolve) => server.listen(other, resolve))
    const binary = script(dir, `mv "${other}" "${socket}"\nexit 1`)
    builtAt(binary, 60)
    const { asked, asks } = asking(false)
    await Effect.runPromise(ensureDaemon({ socket, log, env, binary }, asks))
    server.close()
    expect(asked.times).toBe(1)
  })

  it("checks another daemon that answers while its own is still deciding", async () => {
    const { dir, socket, log } = scratch()
    const binary = script(dir, "exec sleep 5")
    builtAt(binary, 60)
    const server = net.createServer((client) => client.destroy())
    setTimeout(() => server.listen(socket), 200)
    const { asked, asks } = asking(false)
    await Effect.runPromise(ensureDaemon({ socket, log, env, binary }, asks))
    server.close()
    expect(asked.times).toBe(1)
  })

  it("opens both windows on one daemon when two start it at once", async () => {
    const { dir, socket, log } = scratch()
    const binary = script(
      dir,
      `mkdir "${path.join(dir, "lock")}" 2>/dev/null || exit 75\necho "started"\nsleep 0.3\n${serving(socket)}`,
    )
    const opening = () => Effect.runPromise(ensureDaemon({ socket, log, env, binary }, undefined, { againMs: 100 }))
    await Promise.all([opening(), opening()])
    await Effect.runPromise(stopDaemon({ socket }))
    expect(readFileSync(log, "utf8")).toBe("started\n")
  }, 15_000)

  it("says when it starts a daemon and when one answers", async () => {
    const { dir, socket, log } = scratch()
    const binary = script(dir, serving(socket))
    builtAt(binary, -60)
    const said: string[] = []
    const starting = { begun: () => said.push("begun"), answered: () => said.push("answered") }
    await Effect.runPromise(ensureDaemon({ socket, log, env, binary }, undefined, {}, starting))
    expect(said).toEqual(["begun", "answered"])
    await Effect.runPromise(ensureDaemon({ socket, log, env, binary }, undefined, {}, starting))
    await Effect.runPromise(stopDaemon({ socket }))
    expect(said).toEqual(["begun", "answered"])
  }, 15_000)

  it("says a daemon answered before asking about one it didn't start", async () => {
    const { dir, socket, log } = scratch()
    const binary = script(dir, "exit 75")
    builtAt(binary, 60)
    const server = net.createServer((client) => client.destroy())
    setTimeout(() => server.listen(socket), 200)
    const said: string[] = []
    const restart = Effect.sync(() => {
      said.push("asked")
      return false
    })
    const starting = { begun: () => said.push("begun"), answered: () => said.push("answered") }
    await Effect.runPromise(ensureDaemon({ socket, log, env, binary }, { restart }, { againMs: 60_000 }, starting))
    server.close()
    expect(said).toEqual(["begun", "answered", "asked"])
  }, 15_000)

  it("says it started a daemon once, however often that one is refused", async () => {
    const { dir, socket, log } = scratch()
    const binary = script(dir, 'echo "refused"\nexit 75')
    const begun = vi.fn()
    await Effect.runPromise(
      Effect.flip(
        ensureDaemon(
          { socket, log, env, binary },
          undefined,
          { start: 20, againMs: 100 },
          { begun, answered: () => {} },
        ),
      ),
    )
    expect(readFileSync(log, "utf8").split("refused").length).toBeGreaterThan(2)
    expect(begun).toHaveBeenCalledTimes(1)
  }, 15_000)

  it("says so again when it starts one in place of the daemon that answered", async () => {
    const { dir, socket, log } = scratch()
    const first = `mkdir "${path.join(dir, "once")}" 2>/dev/null`
    const binary = script(dir, `if ${first}; then\n(${serving(socket)}) &\nexit 75\nfi\nexit 1`)
    builtAt(binary, 60)
    const said: string[] = []
    const restart = Effect.sync(() => {
      said.push("asked")
      return true
    })
    const starting = { begun: () => said.push("begun"), answered: () => said.push("answered") }
    await Effect.runPromise(
      Effect.flip(ensureDaemon({ socket, log, env, binary }, { restart }, { againMs: 60_000 }, starting)),
    )
    expect(said).toEqual(["begun", "answered", "asked", "begun"])
  }, 15_000)

  it("never says it started a daemon it couldn't", async () => {
    const { socket, log } = scratch()
    const begun = vi.fn()
    const missing = { socket, log, env, binary: "/nonexistent/mozaicd" }
    await Effect.runPromise(Effect.flip(ensureDaemon(missing, undefined, {}, { begun, answered: () => {} })))
    expect(begun).not.toHaveBeenCalled()
  })

  it("stops the daemon answering on a socket and waits for it to exit", async () => {
    const { socket } = scratch()
    const daemon = await running(socket, "server.close(); setTimeout(() => process.exit(), 300)")
    await Effect.runPromise(stopDaemon({ socket }))
    expect(() => process.kill(daemon.pid ?? 0, 0)).toThrow()
  }, 15_000)

  it("starts the daemon with the environment it is given, not the window's own", async () => {
    const { dir, socket, log } = scratch()
    const binary = script(dir, `echo "$MOZAIC_DATA_DIR from $MOZAIC_BIN"\n${serving(socket)}`)
    const given = { PATH: env.PATH, MOZAIC_DATA_DIR: "/dev/data" }
    vi.stubEnv("MOZAIC_BIN", "/installed")
    await Effect.runPromise(ensureDaemon({ socket, log, binary, env: given }))
    vi.unstubAllEnvs()
    await Effect.runPromise(stopDaemon({ socket }))
    expect(readFileSync(log, "utf8")).toBe("/dev/data from \n")
  }, 15_000)

  it("starts one again with the same environment after it is refused", async () => {
    const { dir, socket, log } = scratch()
    const refused = `mkdir "${path.join(dir, "once")}" 2>/dev/null`
    const binary = script(dir, `echo "$MOZAIC_DATA_DIR"\nif ${refused}; then exit 75; fi\n${serving(socket)}`)
    builtAt(binary, -60)
    const given = { PATH: env.PATH, MOZAIC_DATA_DIR: "/dev/data" }
    await Effect.runPromise(ensureDaemon({ socket, log, binary, env: given }, undefined, { againMs: 100 }))
    await Effect.runPromise(stopDaemon({ socket }))
    expect(readFileSync(log, "utf8")).toBe("/dev/data\n/dev/data\n")
  }, 15_000)

  const foldersIn = (given: NodeJS.ProcessEnv, choice: "shared" | "separate" | null = null, packaged = false) =>
    resolveFolders({
      env: given,
      home: "/Users/me",
      packaged,
      choice,
      found: { marked: false, log: true, config: true },
    })

  it("has a version to check only in an installed app that runs its own daemon", () => {
    const resources = "/Applications/Mozaic.app/Contents/Resources"
    const folders = foldersIn({}, null, true)
    expect(place(resources, folders, {}, resources, "0.2.0").version).toBe("0.2.0")
    expect(place(resources, folders, { MOZAIC_DAEMON: "/bin/mozaicd" }, resources, "0.2.0").version).toBeNull()
    expect(place("/repo/app", foldersIn({}), {}, null, "0.2.0").version).toBeNull()
  })

  it("finds the socket, log, and window profile in the folders it is given, and the binary from the environment", () => {
    const own = { MOZAIC_DATA_DIR: "/data", MOZAIC_DAEMON: "/bin/mozaicd" }
    expect(place("/repo/app", foldersIn(own), own)).toMatchObject({
      socket: "/data/mozaicd.sock",
      binary: "/bin/mozaicd",
      profile: "/data/window",
    })
    expect(place("/repo/app", foldersIn({}), {})).toMatchObject({
      socket: "/Users/me/Library/Application Support/Mozaic/mozaicd.sock",
      binary: "/repo/target/debug/mozaicd",
      log: "/Users/me/Library/Logs/Mozaic/mozaicd.log",
    })
    expect(place("/repo/app", foldersIn({}, "separate"), {})).toMatchObject({
      socket: "/Users/me/Library/Application Support/Mozaic Dev/mozaicd.sock",
      profile: "/Users/me/Library/Application Support/Mozaic Dev/window",
      log: "/Users/me/Library/Logs/Mozaic Dev/mozaicd.log",
    })
    const resources = "/Applications/Mozaic.app/Contents/Resources"
    expect(place(`${resources}/app.asar`, foldersIn({}, null, true), {}, resources)).toMatchObject({
      binary: "/Applications/Mozaic.app/Contents/Resources/sdk/target/release/mozaicd",
    })
  })

  it("reads the daemon build from the settings in the config folder it is given", () => {
    const { dir } = scratch()
    writeFileSync(path.join(dir, "settings.toml"), '[extensions."mozaic:devtools"]\ndaemon-build = "release"\n')
    const folders = foldersIn({ MOZAIC_CONFIG_DIR: dir })
    expect(place("/repo/app", folders, {}).faster?.build()).toBe("release")
  })
})

describe("reconnecting to a daemon that restarts", () => {
  const outcomes = () => {
    const seen: string[] = []
    return { seen, outcome: { back: () => seen.push("back"), gaveUp: () => seen.push("gave up") } }
  }

  const settled = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms))

  it("reconnects as soon as a daemon answers again", async () => {
    const { socket } = scratch()
    const { seen, outcome } = outcomes()
    reconnectWhenBack(socket, outcome, 5000)
    await settled(600)
    expect(seen).toEqual([])
    const server = net.createServer((client) => client.destroy()).listen(socket)
    await expect.poll(() => seen, { timeout: 5_000 }).toEqual(["back"])
    server.close()
  }, 10_000)

  it("gives up when no daemon answers within the time", async () => {
    const { socket } = scratch()
    const { seen, outcome } = outcomes()
    reconnectWhenBack(socket, outcome, 500)
    await expect.poll(() => seen, { timeout: 5_000 }).toEqual(["gave up"])
  }, 10_000)

  it("does nothing once cancelled", async () => {
    const { socket } = scratch()
    const { seen, outcome } = outcomes()
    const cancel = reconnectWhenBack(socket, outcome, 500)
    cancel()
    await settled(1200)
    expect(seen).toEqual([])
  }, 10_000)
})
