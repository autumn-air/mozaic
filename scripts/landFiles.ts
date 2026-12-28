import { spawn, spawnSync } from "node:child_process"
import {
  accessSync,
  constants,
  existsSync,
  mkdirSync,
  openSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import os from "node:os"
import path from "node:path"
import {
  combineReady,
  HOOK_TIMEOUT_MS,
  LAST_NAME,
  LOCK_NAME,
  type PushCheckout,
  type PushFailure,
  parseReady,
  pushCheckoutFault,
  READY_NAME,
  STATUS_NAME,
  type Status,
  shouldStartBatch,
  signatureOf,
  toldBy,
  withBranch,
  withoutBranches,
} from "./landPlan.ts"

const SOURCE_TIMEOUT_MS = 30_000
const PUSH_NEEDS = ["node_modules/.bin/tsc", "node_modules/.bin/vitest", "target/extensions", "target/fixtures"]
const configDir = path.join(os.homedir(), ".config", "mozaic")
const sourceFile = path.join(configDir, "land-source")
const hookFile = path.join(configDir, "land-hook")
const switchFile = path.join(configDir, "land")
const watchLog = path.join(os.homedir(), "Library", "Logs", "Mozaic", "deploy-watch.log")

const cleanEnv = () => Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.startsWith("GIT_")))

export const git = (cwd: string, args: readonly string[]) => {
  const run = spawnSync("git", [...args], { cwd, env: cleanEnv(), encoding: "utf8", maxBuffer: 1 << 28 })
  return { ok: run.status === 0, out: (run.stdout ?? "").trim(), err: (run.stderr ?? "").trim() }
}

export const mainRepoOf = (from: string) => {
  const common = git(from, ["rev-parse", "--path-format=absolute", "--git-common-dir"])
  if (!common.ok) throw new Error(`not a git checkout: ${from}`)
  return path.dirname(common.out)
}

export const readPushCheckout = (checkout: string): PushCheckout => {
  if (!existsSync(checkout)) return { folder: null, toplevel: null, changes: null, missing: [] }
  const top = git(checkout, ["rev-parse", "--show-toplevel"])
  const status = git(checkout, ["status", "--porcelain", "--untracked-files=no"])
  return {
    folder: realpathSync(checkout),
    toplevel: top.ok ? top.out : null,
    changes: status.ok ? status.out : null,
    missing: PUSH_NEEDS.filter((needed) => !existsSync(path.join(checkout, needed))),
  }
}

export const readyPushCheckout = (
  repo: string,
  slug: string,
  env: NodeJS.ProcessEnv,
  note: (line: string) => void,
): PushFailure | null => {
  const checkout = `/tmp/mozaic-wt-${slug}`
  const fault = pushCheckoutFault(readPushCheckout(checkout))
  if (fault === null) return null
  note(`making ${checkout} again: ${fault}`)
  for (const args of [
    ["clear", slug],
    ["new", slug],
  ]) {
    const run = spawnSync("scripts/worktree", args, { cwd: repo, env, encoding: "utf8", maxBuffer: 1 << 28 })
    if (run.status !== 0) {
      const said = toldBy(`${run.stdout ?? ""}\n${run.stderr ?? ""}\n${run.error?.message ?? ""}`)
      return { step: `scripts/worktree ${args.join(" ")}`, said }
    }
  }
  const still = pushCheckoutFault(readPushCheckout(checkout))
  return still === null ? null : { step: "checking the new push worktree", said: [still] }
}

const stateDir = (repo: string) => {
  const folder = path.join(repo, ".git", "mozaic-land")
  mkdirSync(folder, { recursive: true })
  return folder
}

const readText = (file: string) => (existsSync(file) ? readFileSync(file, "utf8") : null)

const isExecutable = (file: string) => {
  try {
    accessSync(file, constants.X_OK)
    return true
  } catch {
    return false
  }
}

export const addedBranches = (repo: string) => parseReady(readText(path.join(stateDir(repo), READY_NAME)))

const saveAdded = (repo: string, branches: readonly string[]) =>
  writeFileSync(path.join(stateDir(repo), READY_NAME), `${JSON.stringify(branches)}\n`)

export const addBranch = (repo: string, branch: string) => saveAdded(repo, withBranch(addedBranches(repo), branch))

export const removeBranches = (repo: string, gone: readonly string[]) =>
  saveAdded(repo, withoutBranches(addedBranches(repo), gone))

export const sourceBranches = () => {
  if (!isExecutable(sourceFile)) return []
  const run = spawnSync(sourceFile, {
    encoding: "utf8",
    timeout: SOURCE_TIMEOUT_MS,
    stdio: ["ignore", "pipe", "ignore"],
  })
  return run.status === 0 ? run.stdout.split("\n") : []
}

export const readyBranches = (repo: string) => combineReady(addedBranches(repo), sourceBranches())

export const writeStatus = (repo: string, status: Status) => {
  const text = `${JSON.stringify(status)}\n`
  writeFileSync(path.join(stateDir(repo), STATUS_NAME), text)
  if (isExecutable(hookFile)) {
    spawnSync(hookFile, {
      input: text,
      encoding: "utf8",
      timeout: HOOK_TIMEOUT_MS,
      stdio: ["pipe", "ignore", "ignore"],
    })
  }
}

export const readStatus = (repo: string) => readText(path.join(stateDir(repo), STATUS_NAME))

const alive = (pid: number) => {
  try {
    process.kill(pid, 0)
    return true
  } catch {
    return false
  }
}

const holder = (file: string) => {
  const text = readText(file)
  const pid = text === null ? Number.NaN : Number(JSON.parse(text).pid)
  return Number.isInteger(pid) ? pid : null
}

export const lockHeld = (repo: string) => {
  const pid = holder(path.join(stateDir(repo), LOCK_NAME))
  return pid !== null && alive(pid)
}

export const takeLock = (repo: string, batch: string) => {
  if (lockHeld(repo)) return false
  writeFileSync(path.join(stateDir(repo), LOCK_NAME), JSON.stringify({ pid: process.pid, batch }))
  return true
}

export const releaseLock = (repo: string) => rmSync(path.join(stateDir(repo), LOCK_NAME), { force: true })

type Last = { readonly outcome: "failed" | "landed"; readonly signature: string }

export const rememberOutcome = (repo: string, last: Last) =>
  writeFileSync(path.join(stateDir(repo), LAST_NAME), JSON.stringify(last))

const failedSignatureOf = (repo: string) => {
  const text = readText(path.join(stateDir(repo), LAST_NAME))
  const last: Last | null = text === null ? null : JSON.parse(text)
  return last?.outcome === "failed" ? last.signature : null
}

export const signatureFor = (repo: string, branches: readonly string[]) =>
  signatureOf(
    branches.map((branch) => ({ branch, sha: git(repo, ["rev-parse", "--verify", "-q", branch]).out })),
    git(repo, ["rev-parse", "main"]).out,
  )

const startDetached = (repo: string, say: (line: string) => void) => {
  mkdirSync(path.dirname(watchLog), { recursive: true })
  const log = openSync(watchLog, "a")
  const child = spawn(process.execPath, ["scripts/land.ts", "run", "--push"], {
    cwd: repo,
    detached: true,
    stdio: ["ignore", log, log],
    env: cleanEnv(),
  })
  child.unref()
  say(`started a batch of finished branches (land run --push, pid ${child.pid})`)
}

export const startBatchIfWanted = (repo: string, say: (line: string) => void) => {
  const switchText = readText(switchFile)
  if (switchText === null) return false
  const ready = readyBranches(repo)
  const signature = signatureFor(repo, ready)
  const wanted = shouldStartBatch({
    switchText,
    ready,
    locked: lockHeld(repo),
    signature,
    failedSignature: failedSignatureOf(repo),
  })
  if (wanted) startDetached(repo, say)
  return wanted
}
