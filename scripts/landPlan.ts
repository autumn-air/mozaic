export const LOCK_NAME = "lock"
export const READY_NAME = "ready.json"
export const STATUS_NAME = "status.json"
export const LAST_NAME = "last.json"
export const LAND_EVERY_MS = 60_000
export const HOOK_TIMEOUT_MS = 30_000
export const MOVES_ALLOWED = 3
export const NEEDS_REBASE = "needs a rebase onto main"

export const KNOWN_QUICK_FAILURES: readonly string[] = []

const FEATURES_MARKER = "export const FEATURES"
const ENTRY_OPEN = "  {"
const ENTRY_CLOSE = "  },"
const FAILED_TESTS_SHOWN = 10
const LINES_SHOWN = 12
const WINDOW_ONLY = [/^app\//, /^docs\//, /^CHANGELOG\.md$/]

export type Scope = "restart" | "window"

export type Step = {
  readonly label: string
  readonly command: readonly string[]
  readonly heavy: boolean
  readonly release?: boolean
}

export type BranchState = "waiting" | "in" | "landed" | "out"

export type BranchStatus = {
  readonly branch: string
  readonly state: BranchState
  readonly why: string | null
}

export type Failure = {
  readonly step: string
  readonly tests: readonly string[]
}

export type PushFailure = {
  readonly step: string
  readonly said: readonly string[]
}

export type Status = {
  readonly batch: string
  readonly step: string
  readonly branches: readonly BranchStatus[]
  readonly failed?: Failure
  readonly ignored?: readonly string[]
  readonly pushFailed?: PushFailure
}

const heavy = (label: string, ...command: string[]): Step => ({ label, command, heavy: true })
const light = (label: string, ...command: string[]): Step => ({ label, command, heavy: false })

const WINDOW_STEPS: readonly Step[] = [
  light("typecheck", "bun", "run", "typecheck"),
  light("biome", "bun", "run", "check"),
  light("vitest", "bun", "run", "test"),
]

const RESTART_STEPS: readonly Step[] = [
  heavy("build-wasm", "scripts/build-wasm"),
  heavy("cargo check", "cargo", "check", "--workspace", "--all-targets"),
  heavy("witgen tests", "cargo", "test", "-q", "-p", "mozaic-witgen"),
  heavy("mozaic cli tests", "cargo", "test", "-q", "-p", "mozaicd", "--bin", "mozaic"),
  heavy(
    "daemon tests",
    "cargo",
    "test",
    "-q",
    "-p",
    "mozaicd",
    "--test",
    "daemon",
    "--",
    "--include-ignored",
    "the_app_has_the_generated_types_for_each_protocol",
    "files::",
    "agent::",
    "panels::",
  ),
  heavy("host tests", "cargo", "test", "-q", "-p", "mozaic-host", "--", "--include-ignored"),
  heavy("agent tests", "cargo", "test", "-q", "-p", "agent-extension", "--", "--include-ignored"),
  heavy(
    "extension tests",
    "cargo",
    "test",
    "-q",
    "--no-fail-fast",
    "-p",
    "attention-extension",
    "-p",
    "devtools-extension",
    "-p",
    "catalog-extension",
    "-p",
    "canvas-extension",
    "-p",
    "language-servers-extension",
    "-p",
    "tune-extension",
    "-p",
    "sketch-extension",
    "-p",
    "threads-extension",
  ),
  { ...heavy("sketch fuel in release", "scripts/check-sketch-fuel"), release: true },
  ...WINDOW_STEPS,
]

export const stepsFor = (scope: Scope): readonly Step[] => (scope === "window" ? WINDOW_STEPS : RESTART_STEPS)

export const landedStep = (push: boolean, pushed: boolean) =>
  !push ? "landed" : pushed ? "pushed" : "landed, but the push failed"

export const scopeAfterMove = (moved: readonly string[]): Scope =>
  moved.every((file) => WINDOW_ONLY.some((pattern) => pattern.test(file))) ? "window" : "restart"

export const combineReady = (added: readonly string[], fromSource: readonly string[]): string[] => [
  ...new Set([...added, ...fromSource].map((branch) => branch.trim()).filter(Boolean)),
]

export const parseReady = (text: string | null): string[] => {
  if (text === null) return []
  try {
    const parsed: unknown = JSON.parse(text)
    return Array.isArray(parsed) ? parsed.filter((branch): branch is string => typeof branch === "string") : []
  } catch {
    return []
  }
}

export const withBranch = (ready: readonly string[], branch: string) => combineReady([...ready, branch], [])

export const withoutBranches = (ready: readonly string[], gone: readonly string[]) =>
  ready.filter((branch) => !gone.includes(branch))

const entriesOf = (source: string): string[] => {
  const start = source.indexOf(FEATURES_MARKER)
  if (start < 0) return []
  const entries: string[] = []
  let open: string[] | null = null
  for (const line of source.slice(start).split("\n")) {
    if (open === null && line === ENTRY_OPEN) open = [line]
    else if (open !== null) {
      open.push(line)
      if (line === ENTRY_CLOSE) {
        entries.push(open.join("\n"))
        open = null
      }
    }
  }
  return entries
}

const keyOf = (entry: string) => /key: "([^"]+)"/.exec(entry)?.[1] ?? entry

export const addedEntries = (before: string, after: string, head: string) => {
  const known = new Set([...entriesOf(before), ...entriesOf(head)].map(keyOf))
  return entriesOf(after).filter((entry) => !known.has(keyOf(entry)))
}

export const mergeFeatures = (head: string, before: string, after: string) => {
  const added = addedEntries(before, after, head)
  const start = head.indexOf(FEATURES_MARKER)
  const open = start < 0 ? -1 : head.indexOf("= [", start)
  if (added.length === 0 || open < 0) return head
  const at = open + "= [".length
  return `${head.slice(0, at)}\n${added.join("\n")}${head.slice(at)}`
}

const FAILED_CARGO = /^(?:test )?(\S+) (?:\.\.\.|---) FAILED/
const FAILED_VITEST = /^\s*(?:FAIL|×|✗|✖)\s+(.+?)\s*$/

export const failedTests = (output: string): string[] => {
  const names = output.split("\n").flatMap((line) => {
    const name = FAILED_CARGO.exec(line)?.[1] ?? FAILED_VITEST.exec(line)?.[1]
    return name ? [name] : []
  })
  return [...new Set(names)].slice(0, FAILED_TESTS_SHOWN)
}

export const toldBy = (output: string): string[] =>
  output
    .split("\n")
    .map((line) => line.trimEnd())
    .filter(Boolean)
    .slice(-LINES_SHOWN)

export type PushCheckout = {
  readonly folder: string | null
  readonly toplevel: string | null
  readonly changes: string | null
  readonly missing: readonly string[]
}

export const pushCheckoutFault = ({ folder, toplevel, changes, missing }: PushCheckout): string | null => {
  if (folder === null) return "it isn't there"
  if (toplevel !== folder || changes === null) return "git doesn't see a checkout there"
  const changed = changes.split("\n").filter(Boolean).length
  if (changed > 0) return `tracked files are missing or changed (${changed})`
  return missing.length > 0 ? `missing: ${missing.join(", ")}` : null
}

export type Verdict =
  | { readonly kind: "pass"; readonly ignored: readonly string[] }
  | { readonly kind: "fail"; readonly tests: readonly string[] }

export const judgeStep = (
  exit: number,
  output: string,
  quick: boolean,
  known: readonly string[] = KNOWN_QUICK_FAILURES,
): Verdict => {
  if (exit === 0) return { kind: "pass", ignored: [] }
  const tests = failedTests(output)
  const isKnown = (name: string) => known.some((each) => name.endsWith(each))
  if (quick && tests.length > 0 && tests.every(isKnown)) return { kind: "pass", ignored: tests }
  return { kind: "fail", tests }
}

export const statusOf = (
  batch: string,
  step: string,
  branches: readonly BranchStatus[],
  extra: Pick<Status, "failed" | "ignored" | "pushFailed"> = {},
): Status => ({
  batch,
  step,
  branches,
  ...(extra.failed ? { failed: extra.failed } : {}),
  ...(extra.ignored && extra.ignored.length > 0 ? { ignored: extra.ignored } : {}),
  ...(extra.pushFailed ? { pushFailed: extra.pushFailed } : {}),
})

export const markBranch = (
  branches: readonly BranchStatus[],
  branch: string,
  state: BranchState,
  why: string | null = null,
): BranchStatus[] => branches.map((each) => (each.branch === branch ? { branch, state, why } : each))

export const waitingBranches = (names: readonly string[]): BranchStatus[] =>
  names.map((branch) => ({ branch, state: "waiting", why: null }))

export const stillToPick = (commits: readonly string[], picked: ReadonlySet<string>) =>
  commits.filter((commit) => !picked.has(commit))

export const branchesIn = (branches: readonly BranchStatus[]) =>
  branches.filter((each) => each.state === "in").map((each) => each.branch)

export const batchName = (now: Date) => {
  const pad = (value: number) => String(value).padStart(2, "0")
  const day = `${pad(now.getMonth() + 1)}${pad(now.getDate())}`
  return `${day}-${pad(now.getHours())}${pad(now.getMinutes())}`
}

export type StartInput = {
  readonly switchText: string | null
  readonly ready: readonly string[]
  readonly locked: boolean
  readonly signature: string
  readonly failedSignature: string | null
}

export const landIsOn = (switchText: string | null) => switchText?.trim() === "on"

export const shouldStartBatch = ({ switchText, ready, locked, signature, failedSignature }: StartInput) =>
  landIsOn(switchText) && ready.length > 0 && !locked && signature !== failedSignature

export const signatureOf = (tips: readonly { readonly branch: string; readonly sha: string }[], main: string) =>
  `${main} ${tips.map(({ branch, sha }) => `${branch}@${sha}`).join(" ")}`
