import { type ChildProcess, spawn, spawnSync } from "node:child_process"
import { createHash } from "node:crypto"
import {
  closeSync,
  copyFileSync,
  existsSync,
  mkdirSync,
  openSync,
  readdirSync,
  readFileSync,
  renameSync,
  rmdirSync,
  rmSync,
  statSync,
  unlinkSync,
  writeFileSync,
} from "node:fs"
import net from "node:net"
import os from "node:os"
import path from "node:path"
import { binaryFor, type DaemonBuild, readDaemonBuild, settingsFile } from "../app/src/main/daemonBuild.ts"
import { childEnv, socketIn } from "../app/src/main/identity.ts"
import { settleFolders } from "../app/src/main/identityFiles.ts"
import { goneForGood, type Restart, restartDaemon } from "./deployDaemon.ts"
import {
  type Asked,
  type Changes,
  DEBOUNCE_MS,
  daemonNeedsRestart,
  deployWaitFrom,
  describeChanges,
  dueWithoutQuiet,
  holdEndedBecause,
  isEmpty,
  type Merged,
  mergedFrom,
  needsAnyBuild,
  niced,
  POLL_MS,
  planYours,
  type Reactor,
  reactorRestarts,
  readyToDeploy,
  type Steps,
  splitByRestart,
  stepsFor,
  stillShipped,
  touchesSharedTypes,
  waitUntilQuiet,
  wantsReleaseDaemon,
  YOURS_EVERY_MS,
  type YoursBuild,
  type YoursHeads,
  yoursLine,
} from "./deployPlan.ts"
import { buildYours, headOf, listYours, stillBuilt, yoursDirectory } from "./deployYours.ts"
import { startBatchIfWanted } from "./landFiles.ts"
import { LAND_EVERY_MS } from "./landPlan.ts"
import { ORIGIN_EVERY_MS, type OriginSay, type OriginWatch, readAhead, START, watchOrigin } from "./originAhead.ts"

const USAGE = "usage: scripts/deploy [--watch] [--now]"
const BUILDING = ".building"
const waitingWhy = "waiting for Claude to be quiet"

const root = path.resolve(import.meta.dirname, "..")
const branch = process.env.MOZAIC_DEPLOY_BRANCH ?? "main"
const targetDir = process.env.CARGO_TARGET_DIR ?? path.join(root, "target")
const deployDir = path.join(root, "target", "deploy")
const lockDir = path.join(deployDir, "lock")
const stateFile = path.join(deployDir, "state.json")
const nowFile = path.join(deployDir, "now")
const deployWaitFile = path.join(os.homedir(), ".config", "mozaic", "deploy-wait")
const yoursFile = path.join(deployDir, "yours.json")
const stagedExtensions = path.join(deployDir, "built", "extensions")
const stagedWindow = path.join(deployDir, "dist")
const liveExtensions = path.join(root, "target", "extensions")
const liveWindow = path.join(root, "app", "dist")
const mozaic = path.join(targetDir, "debug", "mozaic")
const mozaicd = process.env.MOZAIC_DAEMON ?? path.join(targetDir, "debug", "mozaicd")
const mozaicdRelease = path.join(targetDir, "release", "mozaicd")
const folders = settleFolders(process.env, false)
const env = childEnv(process.env, folders)
const daemonSocket = socketIn(folders)
const daemonLog = folders.log

type Last = {
  readonly commit: string
  readonly at: string
  readonly merged: readonly Merged[]
  readonly landed: readonly string[]
  readonly failed: string | null
  readonly holdEnded?: string | null
}

type Waiting = {
  readonly commit: string
  readonly since: string
  readonly held: readonly string[]
  readonly why: string
  readonly until?: string | null
}

type State = {
  readonly heldSince?: string | null
  readonly deployed: string | null
  readonly daemon?: string | null
  readonly waiting: Waiting | null
  readonly last: Last | null
}

class StepFailed extends Error {
  readonly left: string
  constructor(message: string, left = "everything running is as it was") {
    super(message)
    this.left = left
  }
}

let holding: readonly string[] | null = null

const say = (line: string) => console.log(`${new Date().toLocaleTimeString("en-GB")} ${line}`)

const sleep = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms))

const git = (...args: readonly string[]) => {
  const ran = spawnSync("git", args, { cwd: root, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] })
  return ran.status === 0 ? ran.stdout.trim() : null
}

const headCommit = () => git("rev-parse", "HEAD")

const checkoutProblem = () => {
  const current = git("rev-parse", "--abbrev-ref", "HEAD")
  if (current !== branch) return `the checkout is on ${current ?? "nothing"}, not ${branch}`
  if (git("status", "--porcelain", "--untracked-files=no")) return "the checkout has uncommitted changes"
  return null
}

const readState = (): State => {
  try {
    return JSON.parse(readFileSync(stateFile, "utf8")) as State
  } catch {
    return { deployed: null, daemon: null, waiting: null, last: null }
  }
}

const writeState = (state: State) => {
  mkdirSync(deployDir, { recursive: true })
  const partial = `${stateFile}.next`
  writeFileSync(partial, `${JSON.stringify(state, null, 2)}\n`)
  renameSync(partial, stateFile)
}

const alive = (pid: number) => {
  try {
    process.kill(pid, 0)
    return true
  } catch {
    return false
  }
}

const takeLock = () => {
  mkdirSync(deployDir, { recursive: true })
  try {
    mkdirSync(lockDir)
  } catch {
    const holder = Number(readFileSync(path.join(lockDir, "pid"), "utf8").trim())
    if (alive(holder)) throw new StepFailed(`another deploy is running, as process ${holder}`)
    rmSync(lockDir, { recursive: true, force: true })
    mkdirSync(lockDir)
  }
  writeFileSync(path.join(lockDir, "pid"), String(process.pid))
  const release = () => {
    if (holding) reportDeploy("dropped", "the deploy stopped before installing", holding.join(", "))
    rmSync(lockDir, { recursive: true, force: true })
  }
  process.on("exit", release)
  for (const signal of ["SIGINT", "SIGTERM"] as const) {
    process.on(signal, () => process.exit(130))
  }
}

const run = (label: string, command: string, args: readonly string[], added: NodeJS.ProcessEnv = {}) => {
  say(label)
  const ran = spawnSync(...niced(command, args), {
    cwd: root,
    stdio: ["ignore", "inherit", "inherit"],
    env: { ...env, ...added },
  })
  if (ran.status !== 0) throw new StepFailed(`${label} failed`)
}

const files = (dir: string, within = ""): string[] => {
  if (!existsSync(dir)) return []
  return readdirSync(path.join(dir, within), { withFileTypes: true }).flatMap((entry) => {
    const relative = path.join(within, entry.name)
    if (entry.name === BUILDING || entry.name === ".DS_Store") return []
    return entry.isDirectory() ? files(dir, relative) : [relative]
  })
}

const sameFile = (a: string, b: string) =>
  existsSync(b) && statSync(a).size === statSync(b).size && readFileSync(a).equals(readFileSync(b))

const sameTree = (stage: string, out: string) => {
  if (existsSync(path.join(out, BUILDING))) return false
  const staged = files(stage)
  const installed = files(out)
  return (
    staged.length === installed.length && staged.every((file) => sameFile(path.join(stage, file), path.join(out, file)))
  )
}

const removeEmptyFolders = (dir: string) => {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (!entry.isDirectory()) continue
    removeEmptyFolders(path.join(dir, entry.name))
    if (readdirSync(path.join(dir, entry.name)).length === 0) rmdirSync(path.join(dir, entry.name))
  }
}

const installTree = (stage: string, out: string) => {
  mkdirSync(out, { recursive: true })
  writeFileSync(path.join(out, BUILDING), "")
  const staged = new Set(files(stage))
  for (const file of files(out)) if (!staged.has(file)) unlinkSync(path.join(out, file))
  for (const file of staged) {
    if (sameFile(path.join(stage, file), path.join(out, file))) continue
    mkdirSync(path.dirname(path.join(out, file)), { recursive: true })
    copyFileSync(path.join(stage, file), path.join(out, file))
  }
  removeEmptyFolders(out)
  unlinkSync(path.join(out, BUILDING))
}

const stagedNames = () =>
  existsSync(stagedExtensions)
    ? stillShipped(
        readdirSync(stagedExtensions).filter((name) => existsSync(path.join(stagedExtensions, name, "mozaic.toml"))),
        (name) => existsSync(path.join(root, "extensions", name, "mozaic.toml")),
      )
    : []

const changedExtensions = () =>
  stagedNames().filter((name) => !sameTree(path.join(stagedExtensions, name), path.join(liveExtensions, name)))

const windowChanged = () => existsSync(stagedWindow) && !sameTree(stagedWindow, liveWindow)

const reactorOf = (extensions: string, name: string): Reactor | null => {
  const folder = path.join(extensions, name)
  if (!existsSync(path.join(folder, "mozaic.toml"))) return null
  const wits = existsSync(path.join(folder, "wit"))
    ? readdirSync(path.join(folder, "wit"))
        .filter((file) => file.endsWith(".wit"))
        .sort()
        .map((file) => readFileSync(path.join(folder, "wit", file), "utf8"))
    : []
  return { wasm: hashOf(path.join(folder, "reactor.wasm")) || null, wit: wits.join("\n") }
}

const reactorWouldRestart = (name: string) => {
  const staged = reactorOf(stagedExtensions, name)
  return staged === null || reactorRestarts(staged, reactorOf(liveExtensions, name))
}

const installExtensions = (names: readonly string[]) => {
  for (const name of names) {
    installTree(path.join(stagedExtensions, name), path.join(liveExtensions, name))
    say(`installed extension ${name}`)
  }
}

const swapInWindow = () => {
  rmSync(liveWindow, { recursive: true, force: true })
  renameSync(stagedWindow, liveWindow)
  say("swapped in the new window")
}

const hashOf = (file: string) => (existsSync(file) ? createHash("sha256").update(readFileSync(file)).digest("hex") : "")

const modifiedAt = (file: string) => (existsSync(file) ? statSync(file).mtimeMs : null)

const daemonBuild = (): DaemonBuild =>
  process.env.MOZAIC_DAEMON ? "debug" : readDaemonBuild(settingsFile(folders.config))

const daemonBinary = (restarting: boolean) =>
  binaryFor({
    build: daemonBuild(),
    debug: mozaicd,
    release: mozaicdRelease,
    releaseBuilt: existsSync(mozaicdRelease),
    restarting,
  })

const daemonIsStale = (state: State) =>
  daemonNeedsRestart({
    recorded: state.daemon ?? null,
    built: hashOf(daemonBinary(false)),
    binaryAt: modifiedAt(daemonBinary(false)),
    startedAt: modifiedAt(daemonSocket),
  })

const answersOnSocket = () =>
  new Promise<boolean>((resolve) => {
    const probe = net.connect(daemonSocket)
    probe.once("connect", () => {
      probe.destroy()
      resolve(true)
    })
    probe.once("error", () => resolve(false))
  })

const listeningPid = () => {
  const ran = spawnSync("/usr/sbin/lsof", ["-t", "-a", "-U", "-c", "mozaicd", daemonSocket], {
    encoding: "utf8",
    stdio: ["ignore", "pipe", "ignore"],
  })
  const pid = Number.parseInt(ran.stdout, 10)
  return Promise.resolve(ran.status === 0 && !Number.isNaN(pid) ? pid : null)
}

let newDaemon: ChildProcess | null = null

const startDaemon = () =>
  new Promise<boolean>((resolve) => {
    mkdirSync(path.dirname(daemonLog), { recursive: true })
    const output = openSync(daemonLog, "a")
    const child = spawn(daemonBinary(true), [], { detached: true, stdio: ["ignore", output, output], env })
    closeSync(output)
    newDaemon = child
    child.once("spawn", () => {
      child.unref()
      resolve(true)
    })
    child.once("error", () => resolve(false))
  })

const stopDaemon = () =>
  Promise.resolve(
    spawnSync(mozaic, ["stop"], { cwd: root, env, stdio: "ignore", timeout: 60_000, killSignal: "SIGKILL" }).status ===
      0,
  )

const restartRunningDaemon = () =>
  restartDaemon({
    pidOf: listeningPid,
    stop: stopDaemon,
    alive,
    start: startDaemon,
    exited: () => newDaemon !== null && goneForGood(newDaemon.exitCode, newDaemon.signalCode),
    now: Date.now,
    answers: answersOnSocket,
    sleep,
    say,
  } satisfies Restart)

const build = (steps: Steps) => {
  if (steps.install) run("bun install", "bun", ["install", "--frozen-lockfile", "--ignore-scripts"])
  if (steps.fetchAgent) run("fetch-agent", "scripts/fetch-agent", [])
  if (steps.rust) {
    run("cargo build -p mozaicd", "cargo", ["build", "--quiet", "-p", "mozaicd"])
    run("scripts/build-wasm", "scripts/build-wasm", [], {
      MOZAIC_BUILT: path.join(deployDir, "built"),
      MOZAIC_SDK: undefined,
      MOZAIC_BUILD_PROFILE: "release",
    })
  }
  if (steps.window) {
    rmSync(stagedWindow, { recursive: true, force: true })
    run("window build", "bun", ["app/scripts/build.ts", "--into", stagedWindow])
  }
}

let releaseBuilding = false

const buildReleaseDaemon = () => {
  if (releaseBuilding) return
  releaseBuilding = true
  say("building the release daemon in the background; it runs when the daemon next restarts")
  const [command, args] = niced("cargo", ["build", "--quiet", "--release", "-p", "mozaicd"])
  const child = spawn(command, args, { cwd: root, stdio: ["ignore", "inherit", "inherit"] })
  child.once("close", (exit) => {
    releaseBuilding = false
    say(exit === 0 ? "built the release daemon" : "couldn't build the release daemon; the debug one keeps serving")
  })
  child.once("error", () => {
    releaseBuilding = false
  })
}

const askClaudes = (): Promise<Asked> =>
  new Promise((resolve) => {
    const [command, args] = process.env.MOZAIC_CLAUDES_COMMAND
      ? ["sh", ["-c", process.env.MOZAIC_CLAUDES_COMMAND]]
      : [mozaic, ["claudes"]]
    let output = ""
    const child = spawn(command as string, args as string[], { cwd: root, env, stdio: ["ignore", "pipe", "pipe"] })
    const timer = setTimeout(() => child.kill("SIGKILL"), 60_000)
    child.stdout.on("data", (chunk) => {
      output += chunk
    })
    child.stderr.on("data", (chunk) => {
      output += chunk
    })
    child.on("error", () => {
      clearTimeout(timer)
      resolve({ exit: null, output: "couldn't run mozaic claudes" })
    })
    child.on("close", (exit) => {
      clearTimeout(timer)
      resolve({ exit, output })
    })
  })

const reportDeploy = (...args: readonly string[]) => {
  spawnSync(mozaic, ["deploy", ...args], { cwd: root, env, stdio: "ignore", timeout: 60_000, killSignal: "SIGKILL" })
}

const clickedDeployNow = () =>
  spawnSync(mozaic, ["deploy", "asked"], { cwd: root, env, stdio: "ignore", timeout: 60_000, killSignal: "SIGKILL" })
    .status === 0

const pressedDeployNow = () => {
  if (existsSync(nowFile)) {
    rmSync(nowFile, { force: true })
    return true
  }
  return clickedDeployNow()
}

const mergedFlags = (merged: readonly Merged[]) =>
  merged.flatMap((each) => ["--merged", each.commit, each.title, each.decision ?? ""])

const reportLanded = (landed: readonly string[], merged: readonly Merged[]) =>
  reportDeploy("landed", ...landed.flatMap((name) => ["--landed", name]), ...mergedFlags(merged))

const readDeployWait = () => {
  try {
    return deployWaitFrom(readFileSync(deployWaitFile, "utf8"))
  } catch {
    return deployWaitFrom(null)
  }
}

const clockTime = (at: number) => new Date(at).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" })

const noteHoldEnd = (endsAt: number | null) => {
  const state = readState()
  if (state.waiting) {
    const until = endsAt === null ? null : new Date(endsAt).toISOString()
    writeState({ ...state, waiting: { ...state.waiting, until } })
  }
  say(
    endsAt === null
      ? "holding until Claude is quiet, however long that takes"
      : `holding until Claude is quiet, or until ${clockTime(endsAt)} at the latest`,
  )
}

const reportHeld = (held: readonly string[], why: string) =>
  reportDeploy("held", ...held.flatMap((name) => ["--held", name]), "--why", why)

const mergedSince = (deployed: string | null, head: string): Merged[] => {
  const range = deployed ? `${deployed}..${head}` : `${head}~20..${head}`
  const log = git("log", "--format=%H%x09%s", "-n", "50", range) ?? ""
  return log
    .split("\n")
    .filter(Boolean)
    .map((line) => {
      const [commit = "", subject = ""] = line.split("\t")
      return mergedFrom(commit.slice(0, 7), subject)
    })
}

const changedPaths = (deployed: string | null, head: string) => {
  if (!deployed) return null
  const listed = git("diff", "--name-only", deployed, head)
  return listed === null ? null : listed.split("\n").filter(Boolean)
}

const buildYourExtensions = (builds: readonly YoursBuild[]) => {
  for (const each of builds) {
    try {
      const built = buildYours(mozaic, root, each.folder, env)
      say(yoursLine(each, built.succeeded))
      if (!built.succeeded && built.said) say(`  ${built.said}`)
    } catch (error) {
      say(yoursLine(each, false))
      say(`  ${error instanceof Error ? error.message : String(error)}`)
    }
  }
}

const readYoursHeads = (): YoursHeads => {
  try {
    return JSON.parse(readFileSync(yoursFile, "utf8")) as YoursHeads
  } catch {
    return {}
  }
}

const writeYoursHeads = (heads: YoursHeads) => {
  mkdirSync(deployDir, { recursive: true })
  const partial = `${yoursFile}.next`
  writeFileSync(partial, `${JSON.stringify(heads, null, 2)}\n`)
  renameSync(partial, yoursFile)
}

const lookAfterYourExtensions = (sharedTypes: boolean) => {
  try {
    const yours = listYours(yoursDirectory(folders.config))
    const heads = Object.fromEntries(yours.map(({ folder }) => [folder, headOf(folder)]))
    const plan = planYours({ folders: yours, sharedTypes, known: readYoursHeads(), heads }, stillBuilt)
    writeYoursHeads(plan.known)
    buildYourExtensions(plan.builds)
  } catch (error) {
    say(`couldn't look after your extensions: ${error instanceof Error ? error.message : String(error)}`)
  }
}

const record = (
  state: State,
  head: string,
  merged: readonly Merged[],
  landed: readonly string[],
  failed: string | null,
  holdEnded: string | null = null,
) => {
  writeState({
    deployed: failed ? state.deployed : head,
    daemon: state.daemon ?? null,
    heldSince: failed ? (state.heldSince ?? null) : null,
    waiting: null,
    last: { commit: head, at: new Date().toISOString(), merged, landed, failed, holdEnded },
  })
  holding = null
  if (failed) reportDeploy("failed", failed)
  else reportLanded(landed, merged)
}

const land = async (head: string, forced: () => boolean, watching: boolean) => {
  const state = readState()
  const merged = mergedSince(state.deployed, head)
  const unfinished = state.waiting !== null || state.last?.failed != null
  if (head === state.deployed && !unfinished) {
    say(`${head.slice(0, 7)} is already deployed`)
    return
  }
  const changed = changedPaths(state.deployed, head)
  const steps = unfinished ? stepsFor(null) : stepsFor(changed)
  if (!needsAnyBuild(steps)) {
    say(`${head.slice(0, 7)} changes nothing that is built`)
    record(state, head, merged, [], null)
    return
  }
  build(steps)
  if (wantsReleaseDaemon(daemonBuild(), steps)) buildReleaseDaemon()
  const daemonStale = steps.rust && daemonIsStale(state)
  const found: Changes = {
    extensions: steps.rust ? changedExtensions() : [],
    daemon: daemonStale,
    window: steps.window && windowChanged(),
  }
  const { now, held } = splitByRestart(found, found.extensions.filter(reactorWouldRestart))
  const landed = describeChanges(now)
  const running = steps.rust ? { ...state, daemon: hashOf(daemonBinary(false)) } : state
  installExtensions(now.extensions)
  if (now.window) swapInWindow()
  if (isEmpty(held)) {
    say(landed.length > 0 ? `landed ${landed.join(", ")}` : "nothing changed that is running")
    record(running, head, merged, landed, null)
    lookAfterYourExtensions(touchesSharedTypes(changed))
    return
  }
  const heldNames = describeChanges(held)
  const heldSince = state.heldSince ?? new Date().toISOString()
  const limit = { wait: readDeployWait, heldSince: Date.parse(heldSince), now: Date.now, endsAt: noteHoldEnd }
  if (!dueWithoutQuiet(limit.wait(), limit.heldSince, limit.now())) {
    writeState({
      ...state,
      heldSince,
      waiting: { commit: head, since: heldSince, held: heldNames, why: waitingWhy, until: null },
    })
    holding = heldNames
    reportHeld(heldNames, waitingWhy)
    say(`holding ${heldNames.join(", ")}: installing them restarts every Claude`)
  }
  const outcome = await waitUntilQuiet({
    ask: askClaudes,
    forced: () => forced() || pressedDeployNow(),
    superseded: () => watching && headCommit() !== head,
    sleep,
    say,
    reason: (why) => reportHeld(heldNames, why),
    limit,
  })
  if (outcome === "superseded") {
    say("main moved while holding, so building again")
    return
  }
  const holdEnded = holdEndedBecause(outcome, limit.wait())
  say(holdEnded)
  installExtensions(held.extensions)
  if (held.daemon) {
    const restarted = await restartRunningDaemon()
    if (restarted.kind === "failed") {
      throw new StepFailed(restarted.why, "the extensions were installed, and the window wasn't")
    }
  }
  if (held.window) swapInWindow()
  record(running, head, merged, [...landed, ...heldNames], null, holdEnded)
  say(`landed ${[...landed, ...heldNames].join(", ")}`)
  lookAfterYourExtensions(touchesSharedTypes(changed))
}

let lastProblem: string | null = null

const attempt = async (forced: () => boolean, watching: boolean) => {
  const problem = checkoutProblem()
  if (problem) {
    if (problem !== lastProblem) say(`not deploying: ${problem}`)
    lastProblem = problem
    return false
  }
  lastProblem = null
  const head = headCommit()
  if (!head) return false
  try {
    await land(head, forced, watching)
  } catch (error) {
    if (!(error instanceof StepFailed)) throw error
    say(`${error.message}; ${error.left}`)
    const state = readState()
    record(state, head, mergedSince(state.deployed, head), [], error.message)
  }
  return true
}

const originSay: OriginSay = {
  behind: (title) => reportDeploy("behind", title),
  caughtUp: () => reportDeploy("caught-up"),
  log: say,
}

const watch = async (forced: () => boolean) => {
  const started = headCommit()
  let settled: string | null = null
  let seen: string | null = null
  let seenAt = 0
  let origin: OriginWatch = START
  let originCheckedAt = 0
  let yoursCheckedAt = 0
  let landCheckedAt = 0
  say(`watching ${branch}; Ctrl-C stops`)
  for (;;) {
    if (Date.now() - originCheckedAt >= ORIGIN_EVERY_MS) {
      originCheckedAt = Date.now()
      origin = watchOrigin(origin, readAhead(root, branch), branch, originSay)
    }
    if (Date.now() - yoursCheckedAt >= YOURS_EVERY_MS) {
      yoursCheckedAt = Date.now()
      lookAfterYourExtensions(false)
    }
    if (Date.now() - landCheckedAt >= LAND_EVERY_MS) {
      landCheckedAt = Date.now()
      try {
        startBatchIfWanted(root, say)
      } catch (error) {
        say(`land: ${error instanceof Error ? error.message : error}`)
      }
    }
    const head = headCommit()
    if (head !== seen) {
      seen = head
      seenAt = Date.now()
    }
    const debounce = head === started ? 0 : DEBOUNCE_MS
    if (head && readyToDeploy({ head, settled, seen, seenAt, now: Date.now(), debounce })) {
      const state = readState()
      if (head === state.deployed && state.waiting === null) {
        settled = head
      } else if (await attempt(forced, true)) {
        if (headCommit() === head) settled = head
      } else {
        seenAt = Date.now()
      }
    }
    await sleep(POLL_MS)
  }
}

const main = async () => {
  const args = process.argv.slice(2)
  const known = ["--watch", "--now"]
  if (args.some((arg) => !known.includes(arg))) {
    console.error(USAGE)
    process.exit(2)
  }
  takeLock()
  const now = args.includes("--now")
  const forced = () => now
  if (args.includes("--watch")) await watch(forced)
  else if (!(await attempt(forced, false))) process.exitCode = 1
  else if (readState().last?.failed) process.exitCode = 1
}

main().catch((error: unknown) => {
  console.error(error instanceof Error ? error.message : error)
  process.exit(1)
})
