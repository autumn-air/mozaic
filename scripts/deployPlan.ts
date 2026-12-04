export const AGENT = "agent"
export const DEBOUNCE_MS = 30_000
export const POLL_MS = 3_000
export const ASK_MS = 10_000

export type Steps = {
  readonly install: boolean
  readonly fetchAgent: boolean
  readonly rust: boolean
  readonly window: boolean
}

export type Changes = {
  readonly extensions: readonly string[]
  readonly daemon: boolean
  readonly window: boolean
}

export type Split = {
  readonly now: Changes
  readonly held: Changes
}

export type Asked = {
  readonly exit: number | null
  readonly output: string
}

export type Outcome = "quiet" | "forced" | "superseded"

export type Merged = {
  readonly commit: string
  readonly title: string
  readonly decision: string | null
}

const RUST_PATHS = [
  /^crates\//,
  /^extensions\//,
  /^fixtures\//,
  /^templates\//,
  /^wit\//,
  /^\.cargo\//,
  /^Cargo\.(toml|lock)$/,
  /^rust-toolchain\.toml$/,
  /^scripts\/build-wasm$/,
]

const WINDOW_PATHS = [/^app\//, /^packages\//, /^package\.json$/, /^bun\.lock$/, /^bunfig\.toml$/]

const INSTALL_PATHS = [/^package\.json$/, /^bun\.lock$/, /^app\/package\.json$/, /^packages\/[^/]+\/package\.json$/]

const FETCH_PATHS = [/^scripts\/fetch-agent$/]

const touches = (paths: readonly string[], patterns: readonly RegExp[]) =>
  paths.some((path) => patterns.some((pattern) => pattern.test(path)))

export const stepsFor = (changed: readonly string[] | null): Steps =>
  changed === null
    ? { install: true, fetchAgent: true, rust: true, window: true }
    : {
        install: touches(changed, INSTALL_PATHS),
        fetchAgent: touches(changed, FETCH_PATHS),
        rust: touches(changed, RUST_PATHS),
        window: touches(changed, WINDOW_PATHS) || touches(changed, RUST_PATHS),
      }

export const needsAnyBuild = (steps: Steps) => steps.install || steps.fetchAgent || steps.rust || steps.window

export const splitByRestart = (changes: Changes): Split => {
  const restartsClaudes = changes.daemon || changes.extensions.includes(AGENT)
  if (!restartsClaudes) return { now: changes, held: { extensions: [], daemon: false, window: false } }
  return {
    now: { extensions: changes.extensions.filter((name) => name !== AGENT), daemon: false, window: false },
    held: {
      extensions: changes.extensions.filter((name) => name === AGENT),
      daemon: changes.daemon,
      window: changes.window,
    },
  }
}

export const isEmpty = (changes: Changes) => changes.extensions.length === 0 && !changes.daemon && !changes.window

export const daemonNeedsRestart = (running: {
  readonly recorded: string | null
  readonly built: string
  readonly binaryAt: number | null
  readonly startedAt: number | null
}) => {
  if (running.recorded !== null) return running.recorded !== running.built
  return running.binaryAt !== null && running.startedAt !== null && running.binaryAt > running.startedAt
}

export const isQuiet = (exit: number | null) => exit === 0

export const describeChanges = (changes: Changes) => [
  ...changes.extensions.map((name) => `extension ${name}`),
  ...(changes.daemon ? ["the daemon"] : []),
  ...(changes.window ? ["the window"] : []),
]

export const mergedFrom = (commit: string, subject: string): Merged => {
  const titled = /^(.*?) \((D\d+)\b/.exec(subject)
  return { commit, title: titled?.[1] ?? subject, decision: titled?.[2] ?? null }
}

export const readyToDeploy = (input: {
  readonly head: string
  readonly settled: string | null
  readonly seen: string | null
  readonly seenAt: number
  readonly now: number
  readonly debounce: number
}) => input.head !== input.settled && input.head === input.seen && input.now - input.seenAt >= input.debounce

export type Waiting = {
  readonly ask: () => Promise<Asked>
  readonly forced: () => boolean | Promise<boolean>
  readonly superseded: () => boolean
  readonly sleep: (ms: number) => Promise<void>
  readonly say: (line: string) => void
  readonly reason?: (why: string) => void
}

export const waitUntilQuiet = async (waiting: Waiting): Promise<Outcome> => {
  let said = ""
  for (;;) {
    if (await waiting.forced()) return "forced"
    if (waiting.superseded()) return "superseded"
    const asked = await waiting.ask()
    if (isQuiet(asked.exit)) return "quiet"
    const why = asked.output.trim() || `mozaic claudes exited ${asked.exit}`
    if (why !== said) {
      said = why
      waiting.reason?.(why)
      waiting.say(`waiting for Claude to be quiet:\n${why}`)
    }
    await waiting.sleep(ASK_MS)
  }
}
