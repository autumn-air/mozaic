import { existsSync } from "node:fs"
import path from "node:path"
import { extensionOutput, shortErrors, testSummary } from "./loopPlan.ts"
import { buildEnv, changedTargets, checksFor, run, runCheck, type Target, targetsOf } from "./loopRun.ts"

const root = path.resolve(import.meta.dirname, "..")
const TEST_TAIL = 60

type Options = {
  readonly names: readonly string[]
  readonly filter: string | null
  readonly ignored: boolean
  readonly build: boolean
}

const parse = (args: readonly string[]): Options | string => {
  const names: string[] = []
  let filter: string | null = null
  let ignored = false
  let build = true
  for (let index = 0; index < args.length; index++) {
    const arg = args[index] ?? ""
    if (arg === "--test") filter = args[++index] ?? ""
    else if (arg === "--ignored") ignored = true
    else if (arg === "--no-build") build = false
    else if (arg.startsWith("-")) return `unknown option ${arg}`
    else names.push(arg)
  }
  if (ignored && filter === null) return "--ignored needs --test <filter>"
  return { names, filter, ignored, build }
}

const folderFor = (name: string) =>
  [`extensions/${name}`, `fixtures/extensions/${name}`, `crates/${name}`, name.replace(/\/$/, "")].find((folder) =>
    existsSync(path.join(root, folder, "Cargo.toml")),
  ) ?? null

const chooseTargets = (names: readonly string[]): Target[] | string => {
  if (names.length === 0) {
    const found = changedTargets(root)
    return found ?? "cannot tell what changed against main"
  }
  const folders = names.map((name) => ({ name, folder: folderFor(name) }))
  const missing = folders.find(({ folder }) => folder === null)
  if (missing) return `no extension or crate named ${missing.name}`
  const extensions = folders.flatMap(({ folder }) => (folder?.includes("crates/") ? [] : [folder ?? ""]))
  const crates = folders.flatMap(({ folder }) => (folder?.includes("crates/") ? [folder] : []))
  return targetsOf(root, { extensions, crates })
}

const seconds = (since: number) => `${((Date.now() - since) / 1000).toFixed(1)}s`

const report = (step: string, target: string, detail: string) => console.log(`${step.padEnd(5)} ${target}  ${detail}`)

const stop = (step: string, target: string, errors: string): never => {
  report(step, target, "FAILED")
  console.log(errors)
  console.log(`loop: stopped at the ${step} step`)
  process.exit(1)
}

const check = (target: Target, env: NodeJS.ProcessEnv) => {
  const started = Date.now()
  for (const step of checksFor(target)) {
    const { failure } = runCheck(root, env, step)
    if (failure) stop("check", target.folder, `${step.label}\n${failure.errors}`)
  }
  report("check", target.folder, `ok ${seconds(started)}`)
}

const mozaicCommand = (env: NodeJS.ProcessEnv): [string, string[]] => {
  const binary = path.join(env.CARGO_TARGET_DIR ?? path.join(root, "target"), "debug/mozaic")
  return existsSync(binary) ? [binary, []] : ["cargo", ["run", "--quiet", "-p", "mozaicd", "--bin", "mozaic", "--"]]
}

const problemLines = (stdout: string) =>
  stdout
    .split("\n")
    .flatMap((line) => {
      try {
        const finished = JSON.parse(line) as {
          problems?: { message: string; at: { file: string; line: number; column: number } | null }[]
        }
        return (finished.problems ?? []).map((problem) =>
          problem.at
            ? `${problem.at.file}:${problem.at.line}:${problem.at.column}: ${problem.message}`
            : problem.message,
        )
      } catch {
        return []
      }
    })
    .slice(0, 15)
    .join("\n")

const build = (target: Target, env: NodeJS.ProcessEnv) => {
  const into = extensionOutput(target.folder)
  if (target.kind !== "extension" || into === null) return
  const started = Date.now()
  const [command, prefix] = mozaicCommand(env)
  const ran = run(command, [...prefix, "build", target.folder, "--into", into, "--json"], { cwd: root, env })
  if (ran.status !== 0) stop("build", target.folder, problemLines(ran.stdout) || shortErrors("", ran.stderr))
  report("build", target.folder, `ok ${seconds(started)}`)
}

const test = (target: Target, env: NodeJS.ProcessEnv, options: Options) => {
  const started = Date.now()
  const args = [
    "nextest",
    "run",
    "-p",
    target.name,
    "--cargo-quiet",
    "--status-level",
    "fail",
    "--final-status-level",
    "slow",
    ...(options.ignored ? ["--run-ignored", "all"] : []),
    "--no-tests",
    "pass",
    options.filter ?? "",
  ]
  const ran = run("cargo", args, { cwd: root, env: { ...env, NEXTEST_TEST_THREADS: env.NEXTEST_TEST_THREADS ?? "3" } })
  const output = `${ran.stdout}\n${ran.stderr}`
  if (ran.status !== 0) stop("test", target.folder, output.trim().split("\n").slice(-TEST_TAIL).join("\n"))
  report("test", target.folder, `ok ${seconds(started)}  ${testSummary(output).replace(/\n/g, " ")}`)
}

const main = () => {
  const options = parse(process.argv.slice(2))
  if (typeof options === "string") {
    console.error(
      `loop: ${options}\nusage: scripts/loop [extension|crate ...] [--test <filter>] [--ignored] [--no-build]`,
    )
    return 2
  }
  const targets = chooseTargets(options.names)
  if (typeof targets === "string") {
    console.error(`loop: ${targets}`)
    return 2
  }
  if (targets.length === 0) {
    console.log("loop: no extension or crate changed against main")
    return 0
  }
  const env = buildEnv(process.env.CARGO_TARGET_DIR ?? null)
  for (const target of targets) {
    check(target, env)
    if (options.build) build(target, env)
    if (options.filter !== null) test(target, env, options)
  }
  return 0
}

process.exit(main())
