export const FOLDS_TARGET = "wasm32-unknown-unknown"
export const REACTOR_TARGET = "wasm32-wasip2"
export const FOLDS_STACK = "-C link-arg=-zstack-size=65536"
export const MAX_ERRORS = 15

export type Workspace = {
  readonly extensions: readonly string[]
  readonly crates: readonly string[]
}

export type Check = {
  readonly label: string
  readonly args: readonly string[]
  readonly rustflags: string | null
}

export type Problem = {
  readonly file: string
  readonly line: number
  readonly column: number
  readonly level: string
  readonly message: string
}

const WRAPPERS = new Set(["time", "env", "exec", "command"])
const SEPARATORS = /&&|\|\||[;|\n&()]/
const ASSIGNMENT = /^[A-Za-z_][A-Za-z0-9_]*=/
const SCRIPTS = ["build-wasm", "test-rust", "test-changed"]
const BUILD_OR_TEST = new Set(["build", "test"])
const WORKTREE = /\/tmp\/mozaic-wt-[a-z0-9-]+/g
const RUST_SOURCE = /\.(rs|toml|wit)$/
const EXTENSION_FOLDER = /^((?:extensions|fixtures\/extensions|templates)\/[^/]+)\//
const CRATE_FOLDER = /^(crates\/[^/]+)\//

const blankQuoted = (command: string) => command.replace(/'[^']*'|"[^"]*"/g, "''")

const withoutWrappers = (tokens: readonly string[]) => {
  const rest = [...tokens]
  while (rest.length > 0) {
    const head = rest[0] ?? ""
    if (head === "nice") rest.splice(0, rest[1] === "-n" ? 3 : 1)
    else if (ASSIGNMENT.test(head) || WRAPPERS.has(head)) rest.shift()
    else if (head === "timeout" || head === "perl") rest.splice(0, head === "perl" ? 3 : 2)
    else break
  }
  return rest
}

const isScript = (token: string) =>
  SCRIPTS.some((name) => token === `scripts/${name}` || token.endsWith(`/scripts/${name}`))

const firstWord = (tokens: readonly string[]) =>
  tokens.find((token) => !token.startsWith("-") && !token.startsWith("+"))

const isCargoTest = (tokens: readonly string[]) => {
  const word = firstWord(tokens.slice(1))
  return word === "test" || word === "nextest"
}

const isMozaic = (token: string) => token === "mozaic" || token.endsWith("/mozaic")

const startsBuildOrTest = (tokens: readonly string[]) => {
  const head = tokens[0] ?? ""
  if (isScript(head)) return true
  if (head === "cargo") {
    if (isCargoTest(tokens)) return true
    const separator = tokens.indexOf("--")
    return (
      separator > 0 && tokens.slice(0, separator).includes("mozaic") && BUILD_OR_TEST.has(tokens[separator + 1] ?? "")
    )
  }
  return isMozaic(head) && BUILD_OR_TEST.has(tokens[1] ?? "")
}

export const runsBuildOrTest = (command: string) =>
  blankQuoted(command)
    .split(SEPARATORS)
    .some((segment) => startsBuildOrTest(withoutWrappers(segment.trim().split(/\s+/).filter(Boolean))))

const worktreeCandidates = (text: string) =>
  [...text.matchAll(WORKTREE)].map((match) => match[0].replace(/-target$/, ""))

export const worktreeRoot = (cwd: string, command: string, exists: (path: string) => boolean) => {
  const fromCwd = worktreeCandidates(cwd).slice(0, 1)
  const candidates = [...fromCwd, ...worktreeCandidates(command)]
  return candidates.find(exists) ?? null
}

export const targetDirOf = (root: string) => `${root}-target`

export const changedWorkspace = (files: readonly string[]): Workspace => {
  const extensions = new Set<string>()
  const crates = new Set<string>()
  for (const file of files) {
    if (!RUST_SOURCE.test(file) && !file.endsWith("/build.rs")) continue
    const extension = EXTENSION_FOLDER.exec(file)?.[1]
    const shared = CRATE_FOLDER.exec(file)?.[1]
    if (extension) extensions.add(extension)
    else if (shared) crates.add(shared)
  }
  return { extensions: [...extensions].sort(), crates: [...crates].sort() }
}

export const packageName = (manifest: string) =>
  /^\[package\][\s\S]*?^name\s*=\s*"([^"]+)"/m.exec(manifest)?.[1] ?? null

export const hasReactorFeature = (manifest: string) => {
  const section = /^\[features\]\s*\n([\s\S]*?)(?=^\[|(?![\s\S]))/m.exec(manifest)?.[1] ?? ""
  return /^reactor\s*=/m.test(section)
}

export const extensionChecks = (folder: string, reactor: boolean): Check[] => {
  const manifest = ["--manifest-path", `${folder}/Cargo.toml`]
  const folds: Check = {
    label: `${FOLDS_TARGET} folds`,
    args: [
      "check",
      "--quiet",
      "--target",
      FOLDS_TARGET,
      ...manifest,
      ...(reactor ? ["--no-default-features", "--features", "folds"] : []),
    ],
    rustflags: FOLDS_STACK,
  }
  if (!reactor) return [folds]
  const reactorCheck: Check = {
    label: `${REACTOR_TARGET} reactor`,
    args: [
      "check",
      "--quiet",
      "--target",
      REACTOR_TARGET,
      ...manifest,
      "--no-default-features",
      "--features",
      "reactor",
    ],
    rustflags: null,
  }
  return [folds, reactorCheck]
}

export const crateChecks = (name: string): Check[] => [
  { label: `${name} host`, args: ["check", "--quiet", "-p", name, "--all-targets"], rustflags: null },
]

export const extensionOutput = (folder: string) =>
  folder.startsWith("fixtures/") ? `target/${folder}` : folder.startsWith("extensions/") ? `target/${folder}` : null

const compilerProblem = (line: string): Problem | null => {
  let parsed: unknown
  try {
    parsed = JSON.parse(line)
  } catch {
    return null
  }
  const record = parsed as { reason?: string; message?: Record<string, unknown> }
  if (record.reason !== "compiler-message" || !record.message) return null
  const level = String(record.message.level)
  if (level !== "error") return null
  const spans = (record.message.spans ?? []) as {
    is_primary?: boolean
    file_name: string
    line_start: number
    column_start: number
  }[]
  const span = spans.find((candidate) => candidate.is_primary) ?? spans[0]
  const code = (record.message.code as { code?: string } | null)?.code
  const message = String(record.message.message)
  return {
    file: span?.file_name ?? "",
    line: span?.line_start ?? 0,
    column: span?.column_start ?? 0,
    level: code ? `${level}[${code}]` : level,
    message,
  }
}

export const compilerProblems = (output: string) =>
  output
    .split("\n")
    .map(compilerProblem)
    .filter((problem): problem is Problem => problem !== null)

export const describeProblem = (problem: Problem) =>
  problem.file
    ? `${problem.file}:${problem.line}:${problem.column}: ${problem.level}: ${problem.message}`
    : `${problem.level}: ${problem.message}`

export const shortErrors = (stdout: string, stderr: string) => {
  const problems = compilerProblems(stdout)
  if (problems.length === 0) return stderr.trim().split("\n").slice(-MAX_ERRORS).join("\n")
  const lines = problems.slice(0, MAX_ERRORS).map(describeProblem)
  const more = problems.length - lines.length
  return more > 0 ? [...lines, `and ${more} more`].join("\n") : lines.join("\n")
}

export const testSummary = (output: string) =>
  output
    .split("\n")
    .filter((line) => /^\s*Summary\b/.test(line))
    .map((line) => line.trim())
    .join("\n")
