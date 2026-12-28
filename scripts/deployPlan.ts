export const AGENT = "agent"
export const DEBOUNCE_MS = 30_000
export const POLL_MS = 3_000
export const ASK_MS = 10_000
export const YOURS_EVERY_MS = 15_000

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

export type Outcome = "quiet" | "forced" | "superseded" | "now" | "timed-out"

export type DeployWait =
  | { readonly kind: "quiet" }
  | { readonly kind: "now" }
  | { readonly kind: "minutes"; readonly minutes: number }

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

const FETCH_PATHS = [/^scripts\/fetch-agent$/, /^scripts\/agent\//]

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

export type Reactor = {
  readonly wasm: string | null
  readonly wit: string
}

const REACTOR_INTERFACES = ["requests", "reacts", "logs"]

const squash = (text: string) => text.replace(/\s+/g, " ").trim()

const interfaceBody = (wit: string, name: string) => {
  const opening = new RegExp(`(^|\\s)interface\\s+${name}\\s*\\{`).exec(wit)
  if (!opening) return ""
  const from = opening.index + opening[0].length
  let depth = 1
  for (let at = from; at < wit.length; at++) {
    if (wit[at] === "{") depth += 1
    if (wit[at] === "}") depth -= 1
    if (depth === 0) return squash(wit.slice(from, at))
  }
  return squash(wit.slice(from))
}

export const reactorSignature = (wit: string) => {
  const bare = wit.replace(/\/\/[^\n]*/g, "")
  const version = /package\s+[^;]+;/.exec(bare)?.[0] ?? ""
  return [squash(version), ...REACTOR_INTERFACES.map((name) => `${name} { ${interfaceBody(bare, name)} }`)].join("\n")
}

export const reactorRestarts = (staged: Reactor, installed: Reactor | null) => {
  if (staged.wasm === null && installed?.wasm == null) return false
  if (installed === null) return true
  return staged.wasm !== installed.wasm || reactorSignature(staged.wit) !== reactorSignature(installed.wit)
}

export const splitByRestart = (changes: Changes, reactorsRestarting: readonly string[]): Split => {
  const restartsClaudes = changes.daemon || (changes.extensions.includes(AGENT) && reactorsRestarting.includes(AGENT))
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

const MINUTE_MS = 60_000

export const deployWaitFrom = (text: string | null): DeployWait => {
  const value = text?.trim() ?? ""
  if (value === "now") return { kind: "now" }
  const minutes = /^\d+$/.test(value) ? Number(value) : 0
  return minutes > 0 ? { kind: "minutes", minutes } : { kind: "quiet" }
}

export const holdEndsAt = (wait: DeployWait, heldSince: number): number | null => {
  if (wait.kind === "now") return heldSince
  return wait.kind === "minutes" ? heldSince + wait.minutes * MINUTE_MS : null
}

export const dueWithoutQuiet = (wait: DeployWait, heldSince: number, now: number): "now" | "timed-out" | null => {
  if (wait.kind === "now") return "now"
  const endsAt = holdEndsAt(wait, heldSince)
  return endsAt !== null && now >= endsAt ? "timed-out" : null
}

const minutesSaid = (minutes: number) => (minutes === 1 ? "the 1 minute" : `the ${minutes} minutes`)

export const holdEndedBecause = (outcome: Outcome, wait: DeployWait) => {
  if (outcome === "forced") return "Deploy now was asked for"
  if (outcome === "now") return "deploy-wait is now, so deploying without waiting for Claude"
  if (outcome === "timed-out" && wait.kind === "minutes") {
    return `${minutesSaid(wait.minutes)} ran out, so deploying while Claude is busy`
  }
  return "Claude is quiet"
}

export type Limit = {
  readonly wait: () => DeployWait
  readonly heldSince: number
  readonly now: () => number
  readonly endsAt?: (endsAt: number | null) => void
}

export type Waiting = {
  readonly limit?: Limit
  readonly ask: () => Promise<Asked>
  readonly forced: () => boolean | Promise<boolean>
  readonly superseded: () => boolean
  readonly sleep: (ms: number) => Promise<void>
  readonly say: (line: string) => void
  readonly reason?: (why: string) => void
}

const limitReached = (limit: Limit | undefined) =>
  limit ? dueWithoutQuiet(limit.wait(), limit.heldSince, limit.now()) : null

export const waitUntilQuiet = async (waiting: Waiting): Promise<Outcome> => {
  let said = ""
  let ends: number | null = null
  for (;;) {
    if (await waiting.forced()) return "forced"
    if (waiting.superseded()) return "superseded"
    const due = limitReached(waiting.limit)
    if (due) return due
    if (waiting.limit) {
      const endsAt = holdEndsAt(waiting.limit.wait(), waiting.limit.heldSince)
      if (endsAt !== ends) waiting.limit.endsAt?.(endsAt)
      ends = endsAt
    }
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

export const stillShipped = (staged: readonly string[], hasSource: (name: string) => boolean) =>
  staged.filter(hasSource)

export const BUILD_NICENESS = 10

export const HEAVY = new URL("./heavy", import.meta.url).pathname

export const niced = (command: string, args: readonly string[]): [string, string[]] => [
  HEAVY,
  ["nice", "-n", String(BUILD_NICENESS), command, ...args],
]

const NOT_COMPILED_INTO_EXTENSIONS = [
  "mozaicd",
  "mozaic-host",
  "mozaic-holder",
  "mozaic-log",
  "mozaic-content",
  "mozaic-test",
  "mozaic-testing",
  "mozaic-fold-test",
]

const SHARED_TYPES_PATHS = [
  /^wit\//,
  /^(fixtures\/)?extensions\/[^/]+\/wit\//,
  new RegExp(`^crates/(?!(${NOT_COMPILED_INTO_EXTENSIONS.join("|")})/)`),
  /^Cargo\.toml$/,
  /^rust-toolchain\.toml$/,
  /^\.cargo\//,
]

export const touchesSharedTypes = (changed: readonly string[] | null) =>
  changed === null || touches(changed, SHARED_TYPES_PATHS)

export type YoursReason = "shared types changed" | "new commits"

export type YoursFolder = {
  readonly name: string
  readonly folder: string
}

export type YoursBuild = YoursFolder & {
  readonly why: YoursReason
}

export type YoursHeads = Readonly<Record<string, string>>

export type YoursLook = {
  readonly folders: readonly YoursFolder[]
  readonly known: YoursHeads
  readonly heads: Readonly<Record<string, string | null>>
}

export type YoursPlan = {
  readonly builds: readonly YoursBuild[]
  readonly known: YoursHeads
}

const rememberedHeads = ({ folders, known, heads }: YoursLook): YoursHeads =>
  Object.fromEntries(
    folders.flatMap(({ folder }) => {
      const head = heads[folder] ?? known[folder]
      return head ? [[folder, head] as const] : []
    }),
  )

export const noticeNewCommits = (look: YoursLook, stillBuilt: (folder: string) => boolean): YoursPlan => ({
  builds: look.folders
    .filter(({ folder }) => {
      const head = look.heads[folder]
      const before = look.known[folder]
      return head && before && head !== before && !stillBuilt(folder)
    })
    .map((each) => ({ ...each, why: "new commits" as const })),
  known: rememberedHeads(look),
})

export const planYours = (
  look: YoursLook & { readonly sharedTypes: boolean },
  stillBuilt: (folder: string) => boolean,
): YoursPlan => {
  if (!look.sharedTypes) return noticeNewCommits(look, stillBuilt)
  return {
    builds: look.folders.map((each) => ({ ...each, why: "shared types changed" as const })),
    known: rememberedHeads(look),
  }
}

export const needsBuilding = (builtAt: number | null, newestFileAt: number | null) =>
  builtAt === null || (newestFileAt !== null && newestFileAt > builtAt)

export const yoursLine = (build: YoursBuild, succeeded: boolean) => {
  const verb = build.why === "shared types changed" ? "rebuild" : "build"
  return succeeded
    ? `${verb === "rebuild" ? "rebuilt" : "built"} your extension ${build.name} (${build.why})`
    : `couldn't ${verb} your extension ${build.name} (${build.why}); the main deploy carries on, and devtools shows why`
}

export const wantsReleaseDaemon = (build: "debug" | "release" | "debug-then-release", steps: Steps) =>
  build !== "debug" && steps.rust
