import { type ChildProcess, execFile, spawn } from "node:child_process"
import fs from "node:fs"
import net from "node:net"
import os from "node:os"
import path from "node:path"
import { Data, type Duration, Effect, Schedule } from "effect"
import { binaryFor, type DaemonBuild, readDaemonBuild, settingsFile } from "./daemonBuild.ts"
import { ALREADY_RUNNING } from "./daemonExit.ts"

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
}

export type Faster = {
  readonly release: string
  readonly build: () => DaemonBuild
}

export const place = (appPath: string, env: NodeJS.ProcessEnv = process.env, packaged: string | null = null): Place => {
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
  }
}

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

type Daemon = Pick<Place, "socket" | "binary" | "log"> & Partial<Pick<Place, "faster">>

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

export type Waits = { readonly start: number; readonly stop: number; readonly againMs: number }

const WAITS: Waits = { start: 200, stop: 200, againMs: 2000 }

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

export const ensureDaemon = (
  daemon: Daemon,
  restart: Effect.Effect<boolean> = Effect.succeed(false),
  waits: Partial<Waits> = {},
  starting = UNWATCHED,
): Effect.Effect<void, CantStart | NeverStarted | NotFound | DidntStop> => {
  const limits = { ...WAITS, ...waits }
  const startOrCheck = start(daemon, limits, starting).pipe(
    Effect.andThen((answering) =>
      answering === "ours" ? Effect.void : ensureDaemon(daemon, restart, waits, starting),
    ),
  )
  const replace = stopDaemon(daemon, limits.stop).pipe(Effect.andThen(startOrCheck))
  return answers(daemon.socket).pipe(
    Effect.matchEffect({
      onFailure: () => startOrCheck,
      onSuccess: () =>
        rebuilt(daemon).pipe(
          Effect.andThen((older) => (older ? restart : Effect.succeed(false))),
          Effect.andThen((restarting) => (restarting ? replace : Effect.void)),
        ),
    }),
  )
}
