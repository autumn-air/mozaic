import { spawnSync } from "node:child_process"
import { appendFileSync, mkdirSync, writeFileSync } from "node:fs"
import path from "node:path"
import {
  addBranch,
  addedBranches,
  git,
  lockHeld,
  mainRepoOf,
  readStatus,
  readyBranches,
  readyPushCheckout,
  releaseLock,
  rememberOutcome,
  removeBranches,
  signatureFor,
  takeLock,
  writeStatus,
} from "./landFiles.ts"
import {
  type BranchStatus,
  batchName,
  branchesIn,
  type Failure,
  judgeStep,
  landedStep,
  MOVES_ALLOWED,
  markBranch,
  mergeFeatures,
  NEEDS_REBASE,
  type PushFailure,
  type Scope,
  type Step,
  scopeAfterMove,
  statusOf,
  stepsFor,
  stillToPick,
  toldBy,
  waitingBranches,
} from "./landPlan.ts"

const USAGE =
  "usage: scripts/land add <branch> | remove <branch> | list | status | run [--push] [--dry-run] [--checks window] [--keep]"
const FEATURES = "app/src/renderer/features.ts"
const CHANGELOG = "CHANGELOG.md"
const PUSH_SLUG = "land-push"
const STEP_TIMEOUT_MS = 45 * 60_000

const here = path.resolve(import.meta.dirname, "..")
const repo = mainRepoOf(here)
const say = (line: string) => console.log(`land: ${line}`)

type Options = { push: boolean; dryRun: boolean; keep: boolean; scope: Scope }

const worktreeEnv = (slug: string) => ({
  ...Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.startsWith("GIT_"))),
  MOZAIC_BUILT: `/tmp/mozaic-built-${slug}`,
  CARGO_TARGET_DIR: `/tmp/mozaic-wt-${slug}-target`,
  MOZAIC_SDK: `/tmp/mozaic-wt-${slug}`,
  MOZAIC_BUILD_PROFILE: "quick",
})

const quiet = (cwd: string, command: string, args: readonly string[], env = worktreeEnv("x")) => {
  const run = spawnSync(command, [...args], { cwd, env, encoding: "utf8", maxBuffer: 1 << 28 })
  return { ok: run.status === 0, out: `${run.stdout ?? ""}${run.stderr ?? ""}${run.error?.message ?? ""}` }
}

const stampOf = (cwd: string, ref: string) => git(cwd, ["rev-parse", ref]).out

const showAt = (cwd: string, ref: string, file: string) => git(cwd, ["show", `${ref}:${file}`]).out

const unmerged = (cwd: string) => git(cwd, ["diff", "--name-only", "--diff-filter=U"]).out.split("\n").filter(Boolean)

const resolveFeatures = (cwd: string, commit: string) => {
  const head = git(cwd, ["show", `HEAD:${FEATURES}`]).out
  const merged = mergeFeatures(head, showAt(cwd, `${commit}^`, FEATURES), showAt(cwd, commit, FEATURES))
  writeFileSync(path.join(cwd, FEATURES), `${merged}\n`)
}

type Operation = { readonly head: string; readonly proceed: readonly string[]; readonly skip: readonly string[] }

const PICK: Operation = {
  head: "CHERRY_PICK_HEAD",
  proceed: ["cherry-pick", "--continue"],
  skip: ["cherry-pick", "--skip"],
}
const REBASE: Operation = { head: "REBASE_HEAD", proceed: ["rebase", "--continue"], skip: ["rebase", "--skip"] }

const settle = (cwd: string, operation: Operation, env: NodeJS.ProcessEnv): boolean => {
  const files = unmerged(cwd)
  if (files.length === 0) return git(cwd, operation.skip).ok
  const commit = stampOf(cwd, operation.head)
  if (files.some((file) => file !== FEATURES && file !== CHANGELOG)) return false
  if (files.includes(FEATURES)) resolveFeatures(cwd, commit)
  if (files.includes(CHANGELOG)) git(cwd, ["checkout", "HEAD", "--", CHANGELOG])
  if (!quiet(cwd, "bun", ["scripts/changelog.ts"], env).ok) return false
  git(cwd, ["add", FEATURES, CHANGELOG])
  return quiet(cwd, "git", ["-c", "core.editor=true", ...operation.proceed], env).ok
}

const replay = (cwd: string, operation: Operation, first: () => boolean, env: NodeJS.ProcessEnv): boolean => {
  if (first()) return true
  for (let guard = 0; guard < 200; guard++) {
    if (!settle(cwd, operation, env)) return false
    const inProgress = git(cwd, ["rev-parse", "-q", "--verify", operation.head]).ok
    if (!inProgress) return true
  }
  return false
}

const pickBranch = (cwd: string, base: string, branch: string, picked: Set<string>, env: NodeJS.ProcessEnv) => {
  const before = stampOf(cwd, "HEAD")
  const brought = git(cwd, ["rev-list", "--reverse", "--no-merges", `${base}..${branch}`])
    .out.split("\n")
    .filter(Boolean)
  const commits = stillToPick(brought, picked)
  for (const commit of commits) {
    const done = replay(cwd, PICK, () => git(cwd, ["cherry-pick", commit]).ok, env)
    if (!done) {
      git(cwd, ["cherry-pick", "--abort"])
      git(cwd, ["reset", "--hard", before])
      return false
    }
  }
  for (const commit of commits) picked.add(commit)
  return true
}

const regenerateChangelog = (cwd: string, env: NodeJS.ProcessEnv) => {
  quiet(cwd, "bun", ["scripts/changelog.ts"], env)
  if (git(cwd, ["status", "--porcelain", CHANGELOG]).out === "") return
  git(cwd, ["add", CHANGELOG])
  quiet(cwd, "git", ["commit", "-q", "-m", "Regenerate CHANGELOG.md for the batch"], env)
}

const runStep = (cwd: string, step: Step, env: NodeJS.ProcessEnv, logFile: string) => {
  const command = step.heavy ? ["scripts/heavy", ...step.command] : [...step.command]
  const run = spawnSync(command[0] ?? "", command.slice(1), {
    cwd,
    env,
    encoding: "utf8",
    maxBuffer: 1 << 29,
    timeout: STEP_TIMEOUT_MS,
  })
  const output = `${run.stdout ?? ""}${run.stderr ?? ""}`
  appendFileSync(logFile, `== ${step.label} (exit ${run.status})\n${output}\n`)
  const quick = !step.release && env.MOZAIC_BUILD_PROFILE === "quick"
  return judgeStep(run.status ?? 1, output, quick)
}

type Outcome = { readonly failed: Failure | null; readonly ignored: readonly string[] }

const runChecks = (
  cwd: string,
  scope: Scope,
  env: NodeJS.ProcessEnv,
  logFile: string,
  report: (step: string, ignored: readonly string[]) => void,
): Outcome => {
  const ignored: string[] = []
  for (const step of stepsFor(scope)) {
    report(step.label, ignored)
    say(`${step.label}`)
    const verdict = runStep(cwd, step, env, logFile)
    if (verdict.kind === "fail") return { failed: { step: step.label, tests: verdict.tests }, ignored }
    if (verdict.ignored.length > 0) {
      say(`${step.label}: ignored the known quick-build failure ${verdict.ignored.join(", ")}`)
      ignored.push(...verdict.ignored)
    }
  }
  return { failed: null, ignored }
}

const PUSH_COMMANDS = [
  ["fetch", "-q", "origin"],
  ["merge", "--ff-only", "-q", "main"],
  ["push", "origin", "HEAD:main"],
]

const pushFromWorktree = (env: NodeJS.ProcessEnv, logFile: string): PushFailure | null => {
  const note = (line: string) => {
    say(line)
    appendFileSync(logFile, `${line}\n`)
  }
  const unready = readyPushCheckout(repo, PUSH_SLUG, env, note)
  if (unready) return unready
  for (const args of PUSH_COMMANDS) {
    const step = `git ${args.join(" ")}`
    const run = quiet(`/tmp/mozaic-wt-${PUSH_SLUG}`, "git", args, worktreeEnv(PUSH_SLUG))
    appendFileSync(logFile, `== ${step} (${run.ok ? "ok" : "failed"})\n${run.out}\n`)
    if (!run.ok) return { step, said: toldBy(run.out) }
  }
  return null
}

const reportPush = (failure: PushFailure | null, logFile: string) => {
  if (failure === null) return say("pushed")
  const report = [
    `the push failed at ${failure.step}; main is landed here and the push can be run again (log ${logFile})`,
    ...failure.said,
  ]
  for (const line of report) say(line)
  appendFileSync(logFile, `${report.join("\n")}\n`)
}

const cleanUp = (slug: string, branch: string, env: NodeJS.ProcessEnv) => {
  spawnSync("scripts/worktree", ["done", slug], { cwd: repo, env, stdio: "ignore" })
  git(repo, ["worktree", "remove", "--force", `/tmp/mozaic-wt-${slug}`])
  git(repo, ["branch", "-D", branch])
}

const run = (options: Options) => {
  const batch = batchName(new Date())
  if (!takeLock(repo, batch)) {
    say("a batch is already running")
    return 0
  }
  const names = readyBranches(repo)
  const slug = `land-${batch}`
  const env = worktreeEnv(slug)
  const checkout = `/tmp/mozaic-wt-${slug}`
  const logs = path.join(repo, ".git", "mozaic-land", "logs")
  mkdirSync(logs, { recursive: true })
  const logFile = path.join(logs, `${batch}.log`)
  let branches: BranchStatus[] = waitingBranches(names)
  const publish = (step: string, extra: Parameters<typeof statusOf>[3] = {}) =>
    writeStatus(repo, statusOf(batch, step, branches, extra))
  const finish = (code: number, step: string, extra: Parameters<typeof statusOf>[3] = {}) => {
    publish(step, extra)
    releaseLock(repo)
    return code
  }
  const failBatch = (failed: Failure, ignored: readonly string[] = []) => {
    say(`failed at ${failed.step}${failed.tests.length ? `: ${failed.tests.join(", ")}` : ""} (log ${logFile})`)
    rememberOutcome(repo, { outcome: "failed", signature: signatureFor(repo, names) })
    if (!options.keep) cleanUp(slug, slug, env)
    return finish(1, "failed", { failed, ignored })
  }
  try {
    if (names.length === 0) {
      say("nothing is ready to land")
      return finish(0, "empty")
    }
    publish("starting")
    const made = spawnSync("scripts/worktree", ["new", slug, "--at", "main"], { cwd: repo, env, encoding: "utf8" })
    if (made.status !== 0) return failBatch({ step: "worktree", tests: [made.stderr.trim().split("\n").pop() ?? ""] })
    let base = stampOf(repo, "main")
    const picked = new Set<string>()
    for (const branch of names) {
      publish("picking")
      if (!git(repo, ["rev-parse", "--verify", "-q", branch]).ok) {
        branches = markBranch(branches, branch, "out", "there is no such branch")
      } else if (pickBranch(checkout, base, branch, picked, env)) {
        branches = markBranch(branches, branch, "in")
        say(`${branch} is in`)
      } else {
        branches = markBranch(branches, branch, "out", NEEDS_REBASE)
        say(`${branch} is out: ${NEEDS_REBASE}`)
      }
    }
    if (branchesIn(branches).length === 0) return failBatch({ step: "picking", tests: [] })
    regenerateChangelog(checkout, env)
    let scope = options.scope
    let ignored: readonly string[] = []
    for (let moves = 0; ; moves++) {
      const outcome = runChecks(checkout, scope, env, logFile, (step) => publish(step, { ignored }))
      ignored = [...ignored, ...outcome.ignored]
      if (outcome.failed) return failBatch(outcome.failed, ignored)
      const now = stampOf(repo, "main")
      if (now === base) break
      if (moves >= MOVES_ALLOWED) return failBatch({ step: "main keeps moving", tests: [] }, ignored)
      publish("rebasing")
      const moved = git(repo, ["diff", "--name-only", `${base}..${now}`])
        .out.split("\n")
        .filter(Boolean)
      const onto = replay(checkout, REBASE, () => git(checkout, ["rebase", "main"]).ok, env)
      if (!onto) {
        git(checkout, ["rebase", "--abort"])
        return failBatch({ step: "rebase onto the new main", tests: [] }, ignored)
      }
      base = now
      scope = options.scope === "window" ? "window" : scopeAfterMove(moved)
    }
    if (options.dryRun) {
      say("dry run: stopping before the fast-forward and the push")
      console.log(git(checkout, ["log", "--oneline", `${base}..HEAD`]).out)
      cleanUp(slug, slug, env)
      return finish(0, "dry run passed", { ignored })
    }
    publish("landing")
    const onMain = git(repo, ["rev-parse", "--abbrev-ref", "HEAD"]).out === "main"
    const clean = git(repo, ["status", "--porcelain", "--untracked-files=no"]).out === ""
    if (!onMain || !clean) return failBatch({ step: "the main checkout is not on a clean main", tests: [] }, ignored)
    if (!git(repo, ["merge", "--ff-only", slug]).ok) return failBatch({ step: "fast-forward main", tests: [] }, ignored)
    const landed = branchesIn(branches)
    for (const branch of landed) branches = markBranch(branches, branch, "landed")
    removeBranches(repo, landed)
    rememberOutcome(repo, { outcome: "landed", signature: signatureFor(repo, names) })
    say(`landed ${landed.join(", ")}`)
    publish("landed", { ignored })
    let pushFailed: PushFailure | null = null
    if (options.push) {
      publish("pushing", { ignored })
      pushFailed = pushFromWorktree(env, logFile)
      reportPush(pushFailed, logFile)
    }
    cleanUp(slug, slug, env)
    const pushed = options.push && pushFailed === null
    return finish(0, landedStep(options.push, pushed), { ignored, ...(pushFailed ? { pushFailed } : {}) })
  } catch (error) {
    say(error instanceof Error ? error.message : String(error))
    return failBatch({ step: "land itself", tests: [] })
  }
}

const parseRun = (args: readonly string[]): Options | string => {
  const options: Options = { push: false, dryRun: false, keep: false, scope: "restart" }
  for (let at = 0; at < args.length; at++) {
    const arg = args[at]
    if (arg === "--push") options.push = true
    else if (arg === "--dry-run") options.dryRun = true
    else if (arg === "--keep") options.keep = true
    else if (arg === "--checks" && args[++at] === "window") options.scope = "window"
    else return `unknown option ${arg}`
  }
  return options
}

const main = () => {
  const [command, ...rest] = process.argv.slice(2)
  if ((command === "add" || command === "remove") && rest[0]) {
    if (command === "add") addBranch(repo, rest[0])
    else removeBranches(repo, [rest[0]])
    return 0
  }
  if (command === "list") {
    const ready = readyBranches(repo)
    console.log(ready.length ? ready.join("\n") : "nothing is ready to land")
    return 0
  }
  if (command === "status") {
    console.log(readStatus(repo) ?? "no batch yet")
    console.log(lockHeld(repo) ? "a batch is running" : "no batch is running")
    console.log(`added by hand: ${addedBranches(repo).join(", ") || "none"}`)
    return 0
  }
  if (command === "run") {
    const options = parseRun(rest)
    if (typeof options === "string") {
      console.error(`${options}\n${USAGE}`)
      return 2
    }
    return run(options)
  }
  console.error(USAGE)
  return 2
}

process.exit(main())
