import { type ChildProcess, execFile, spawn } from "node:child_process"
import fs from "node:fs"
import net from "node:net"
import os from "node:os"
import path from "node:path"
import { Data, type Duration, Effect, Schedule } from "effect"
import WebSocket from "ws"
import { binaryFor, type DaemonBuild, readDaemonBuild, settingsFile } from "./daemonBuild.ts"
import { ALREADY_RUNNING } from "./daemonExit.ts"
import { type Newer, type Origin, OWN_VERSION, type Running, versionStep } from "./version.ts"

export class NotAnswering extends Data.TaggedError("NotAnswering")<{ readonly socket: string }> {}

export class NeverStarted extends Data.TaggedError("NeverStarted")<{
  readonly binary: string
  readonly log: string
}> {
  override get message() {
    return `mozaicd (${this.binary}) didn't start answering. Its log is ${this.log}.`
  }
}

export type Place = {
  readonly socket: string
  readonly binary: string
  readonly log: string
  readonly profile: string
  readonly faster: Faster | null
  readonly version: string | null
}

export type Faster = {
  readonly release: string
  readonly build: () => DaemonBuild
}

export const place = (
  appPath: string,
  env: NodeJS.ProcessEnv = process.env,
  packaged: string | null = null,
  ownVersion = OWN_VERSION,
): Place => {
  const home = os.homedir()
  const data = env.MOZAIC_DATA_DIR ?? path.join(home, "Library/Application Support/Mozaic")
  return {
    socket: path.join(data, "mozaicd.sock"),
    binary:
      env.MOZAIC_DAEMON ??
      (packaged === null
        ? path.join(appPath, "../target/debug/mozaicd")
        : path.join(packaged, "sdk/target/release/mozaicd")),
    log: path.join(home, "Library/Logs/Mozaic/mozaicd.log"),
    profile: path.join(data, "window"),
    faster:
      env.MOZAIC_DAEMON !== undefined || packaged !== null
        ? null
        : {
            release: path.join(appPath, "../target/release/mozaicd"),
            build: () => readDaemonBuild(settingsFile(env)),
          },
    version: env.MOZAIC_DAEMON !== undefined || packaged === null ? null : ownVersion,
  }
}

export const mozaicBeside = (binary: string) => path.join(path.dirname(binary), "mozaic")

export const answers = (socket: string) =>
  Effect.callback<void, NotAnswering>((resume) => {
    const probe = net.connect(socket)
    probe.once("connect", () => {
      probe.destroy()
      resume(Effect.void)
    })
    probe.once("error", () => resume(Effect.fail(new NotAnswering({ socket }))))
    return Effect.sync(() => probe.destroy())
  })

const RECONNECT_SPACING_MS = 250

export const RECONNECT_MS = 30_000

export const comesBack = (socket: string, milliseconds = RECONNECT_MS) =>
  answers(socket).pipe(
    Effect.retry(every(Math.ceil(milliseconds / RECONNECT_SPACING_MS), `${RECONNECT_SPACING_MS} millis`)),
  )

export const reconnectWhenBack = (
  socket: string,
  outcome: { readonly back: () => void; readonly gaveUp: () => void },
  milliseconds = RECONNECT_MS,
) => {
  let current = true
  Effect.runPromise(
    comesBack(socket, milliseconds).pipe(
      Effect.match({
        onSuccess: () => {
          if (current) outcome.back()
        },
        onFailure: () => {
          if (current) outcome.gaveUp()
        },
      }),
    ),
  )
  return () => {
    current = false
  }
}

export class CantStart extends Data.TaggedError("CantStart")<{ readonly binary: string; readonly cause: Error }> {
  override get message() {
    return `couldn't start mozaicd (${this.binary}): ${this.cause.message}`
  }
}

const startDetached = (binary: string, log: string) =>
  Effect.callback<ChildProcess, CantStart>((resume) => {
    fs.mkdirSync(path.dirname(log), { recursive: true })
    const output = fs.openSync(log, "a")
    const child = spawn(binary, [], { detached: true, stdio: ["ignore", output, output] })
    fs.closeSync(output)
    child.once("spawn", () => {
      child.unref()
      resume(Effect.succeed(child))
    })
    child.once("error", (cause) => resume(Effect.fail(new CantStart({ binary, cause }))))
  })

export class NotFound extends Data.TaggedError("NotFound")<{ readonly socket: string }> {
  override get message() {
    return `couldn't find the mozaicd answering on ${this.socket}, so the rebuilt one wasn't started.`
  }
}

export class DidntStop extends Data.TaggedError("DidntStop")<{ readonly pid: number }> {
  override get message() {
    return `mozaicd (process ${this.pid}) didn't stop, so the rebuilt one wasn't started.`
  }
}

type Daemon = Pick<Place, "socket" | "binary" | "log"> & Partial<Pick<Place, "faster" | "version">>

const chosen = ({ binary, faster }: Daemon, restarting: boolean) =>
  faster
    ? binaryFor({
        build: faster.build(),
        debug: binary,
        release: faster.release,
        releaseBuilt: fs.existsSync(faster.release),
        restarting,
      })
    : binary

const PROBE_SPACING = "50 millis"

const every = (attempts: number, spacing: Duration.Input = PROBE_SPACING) => ({
  schedule: Schedule.spaced(spacing),
  times: attempts,
})

const rebuilt = (daemon: Daemon) =>
  Effect.sync(() => {
    try {
      return fs.statSync(chosen(daemon, false)).mtimeMs > fs.statSync(daemon.socket).mtimeMs
    } catch {
      return false
    }
  })

const listening = (socket: string) =>
  Effect.callback<number, NotFound>((resume) => {
    execFile("/usr/sbin/lsof", ["-t", socket], (error, stdout) => {
      const pid = Number.parseInt(stdout, 10)
      resume(error || Number.isNaN(pid) ? Effect.fail(new NotFound({ socket })) : Effect.succeed(pid))
    })
  })

const SAYS_WITHIN_MS = 3000

export const runningVersion = (socket: string, milliseconds = SAYS_WITHIN_MS) =>
  Effect.callback<Running>((resume) => {
    const daemon = new WebSocket("ws://mozaicd/", { createConnection: () => net.connect(socket) })
    let running: Running = { kind: "unknown" }
    const done = () => {
      clearTimeout(waiting)
      resume(Effect.succeed(running))
      daemon.terminate()
    }
    const waiting = setTimeout(done, milliseconds)
    daemon.on("upgrade", ({ headers }) => {
      const said = headers["x-mozaic-version"]
      running = said === undefined ? { kind: "silent" } : { kind: "said", text: String(said).trim() }
    })
    daemon.once("open", done)
    daemon.on("error", done)
  })

const IN_AN_APP = ".app/Contents/Resources/sdk/target/release/mozaicd"

export const startedFrom = (pid: number) =>
  Effect.callback<Origin>((resume) => {
    execFile("/bin/ps", ["-ww", "-o", "comm=", "-p", String(pid)], (_, stdout) => {
      const program = stdout.trimEnd()
      resume(Effect.succeed(path.isAbsolute(program) && program.endsWith(IN_AN_APP) ? "app" : "elsewhere"))
    })
  })

const isQuiet = ({ socket, binary }: Daemon, milliseconds: number) =>
  Effect.callback<boolean>((resume) => {
    execFile(
      mozaicBeside(binary),
      ["claudes"],
      { env: { ...process.env, MOZAIC_SOCKET: socket }, timeout: milliseconds, killSignal: "SIGKILL" },
      (error) => resume(Effect.succeed(error === null)),
    )
  })

export type Waits = {
  readonly start: number
  readonly stop: number
  readonly againMs: number
  readonly sayMs: number
  readonly quietMs: number
}

const WAITS: Waits = { start: 200, stop: 200, againMs: 2000, sayMs: SAYS_WITHIN_MS, quietMs: 10_000 }

export type Asks = {
  readonly restart: Effect.Effect<boolean>
  readonly newer: (found: Newer) => Effect.Effect<boolean>
}

const UNASKED: Asks = { restart: Effect.succeed(false), newer: () => Effect.succeed(true) }

export type Starting = { readonly begun: () => void; readonly answered: () => void }

const UNWATCHED: Starting = { begun: () => {}, answered: () => {} }

const isAnswering = (socket: string) =>
  answers(socket).pipe(Effect.match({ onSuccess: () => true, onFailure: () => false }))

const hasExited = (child: ChildProcess) => child.exitCode !== null || child.signalCode !== null

const isServedBy = (socket: string, child: ChildProcess) =>
  listening(socket).pipe(Effect.match({ onSuccess: (pid) => pid === child.pid, onFailure: () => true }))

const start = (daemon: Daemon, { start: attempts, againMs }: Waits, starting: Starting) =>
  Effect.gen(function* () {
    const { socket, log } = daemon
    const binary = chosen(daemon, true)
    let child = yield* startDetached(binary, log)
    let startedAt = Date.now()
    starting.begun()
    for (let attempt = 0; attempt <= attempts; attempt++) {
      const exited = hasExited(child)
      if (yield* isAnswering(socket)) {
        starting.answered()
        return !exited && (yield* isServedBy(socket, child)) ? "ours" : "another"
      }
      if (exited && child.exitCode !== ALREADY_RUNNING) break
      if (exited && Date.now() - startedAt >= againMs) {
        child = yield* startDetached(binary, log)
        startedAt = Date.now()
      }
      yield* Effect.sleep(PROBE_SPACING)
    }
    return yield* new NeverStarted({ binary, log })
  })

const alive = (pid: number) => {
  try {
    process.kill(pid, 0)
    return true
  } catch (error) {
    return (error as NodeJS.ErrnoException).code !== "ESRCH"
  }
}

const stop = (pid: number, attempts: number) =>
  Effect.try(() => process.kill(pid, "SIGTERM")).pipe(
    Effect.ignore,
    Effect.andThen(
      Effect.suspend(() => (alive(pid) ? Effect.fail(new DidntStop({ pid })) : Effect.void)).pipe(
        Effect.retry(every(attempts)),
      ),
    ),
  )

export const stopDaemon = ({ socket }: Pick<Place, "socket">, attempts = 200) =>
  listening(socket).pipe(Effect.andThen((pid) => stop(pid, attempts)))

const servingPid = (socket: string) =>
  listening(socket).pipe(Effect.match({ onSuccess: (pid): number | null => pid, onFailure: () => null }))

const lookAt = ({ socket, version }: Daemon, { sayMs }: Waits) =>
  Effect.gen(function* () {
    const own = version ?? null
    if (own === null) return { pid: null, step: { kind: "build" } as const }
    const pid = yield* servingPid(socket)
    const from = pid === null ? "elsewhere" : yield* startedFrom(pid)
    const running = yield* runningVersion(socket, sayMs)
    return { pid, step: versionStep({ own, running, from }) }
  })

export type Opening = "ready" | "quit"

export const ensureDaemon = (
  daemon: Daemon,
  asks: Partial<Asks> = {},
  waits: Partial<Waits> = {},
  starting = UNWATCHED,
): Effect.Effect<Opening, CantStart | NeverStarted | NotFound | DidntStop> => {
  const { restart, newer } = { ...UNASKED, ...asks }
  const limits = { ...WAITS, ...waits }
  const checkAgain = Effect.suspend(() => ensureDaemon(daemon, asks, waits, starting))
  const startOrCheck = start(daemon, limits, starting).pipe(
    Effect.andThen((answering) => (answering === "ours" ? Effect.succeed<Opening>("ready") : checkAgain)),
  )

  const replace = (pid: number | null) =>
    Effect.gen(function* () {
      if (pid !== null && (yield* servingPid(daemon.socket)) !== pid) return yield* checkAgain
      yield* pid === null ? stopDaemon(daemon, limits.stop) : stop(pid, limits.stop)
      return yield* startOrCheck
    })

  const checkRunning = Effect.gen(function* () {
    const { pid, step } = yield* lookAt(daemon, limits)
    if (step.kind === "newer") return (yield* newer(step.newer)) ? "ready" : "quit"
    if (step.kind === "replace" || step.kind === "ask") {
      const quiet = step.kind === "replace" && (yield* isQuiet(daemon, limits.quietMs))
      return quiet || (yield* restart) ? yield* replace(pid) : "ready"
    }
    if (step.kind === "unreadable")
      console.error(`mozaic: the daemon's version ${JSON.stringify(step.text)} isn't one Mozaic can read`)
    return (yield* rebuilt(daemon)) && (yield* restart) ? yield* replace(pid) : "ready"
  })

  return answers(daemon.socket).pipe(
    Effect.matchEffect({ onFailure: () => startOrCheck, onSuccess: () => checkRunning }),
  )
}
