import { ALREADY_RUNNING } from "../app/src/main/daemonExit.ts"

export const EXIT_ATTEMPTS = 100
export const ANSWER_MS = 180_000
export const POLL_DAEMON_MS = 100

export type Restart = {
  readonly pidOf: () => Promise<number | null>
  readonly stop: () => Promise<boolean>
  readonly alive: (pid: number) => boolean
  readonly start: () => Promise<boolean>
  readonly exited: () => boolean
  readonly now: () => number
  readonly answers: () => Promise<boolean>
  readonly sleep: (ms: number) => Promise<void>
  readonly say: (line: string) => void
}

export type Restarted =
  | { readonly kind: "restarted" }
  | { readonly kind: "idle" }
  | { readonly kind: "failed"; readonly why: string }

export const goneForGood = (code: number | null, signal: NodeJS.Signals | null) =>
  signal !== null || (code !== null && code !== ALREADY_RUNNING)

const until = async (restart: Restart, attempts: number, done: () => boolean | Promise<boolean>) => {
  for (let attempt = 0; attempt < attempts; attempt++) {
    if (await done()) return true
    await restart.sleep(POLL_DAEMON_MS)
  }
  return done()
}

const untilAnswering = async (restart: Restart) => {
  const deadline = restart.now() + ANSWER_MS
  while (!(await restart.answers())) {
    if (restart.exited()) return "the new daemon stopped before it answered"
    if (restart.now() >= deadline) return `the new daemon didn't answer within ${ANSWER_MS / 60_000} minutes`
    await restart.sleep(POLL_DAEMON_MS)
  }
  return null
}

export const restartDaemon = async (restart: Restart): Promise<Restarted> => {
  const pid = await restart.pidOf()
  if (pid === null) {
    restart.say("no daemon is running, so the new one starts with the next one")
    return { kind: "idle" }
  }
  restart.say(`stopping the daemon, process ${pid}`)
  if (!(await restart.stop())) return { kind: "failed", why: "mozaic stop failed, so the daemon was not restarted" }
  if (!(await until(restart, EXIT_ATTEMPTS, () => !restart.alive(pid)))) {
    return { kind: "failed", why: `the daemon (process ${pid}) didn't exit, so the new one wasn't started` }
  }
  if (!(await restart.answers())) {
    restart.say("starting the new daemon")
    if (!(await restart.start())) return { kind: "failed", why: "the new daemon couldn't be started" }
  }
  const why = await untilAnswering(restart)
  if (why) return { kind: "failed", why }
  return { kind: "restarted" }
}
