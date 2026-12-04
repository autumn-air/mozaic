import { spawnSync } from "node:child_process"
import { existsSync, readFileSync } from "node:fs"
import path from "node:path"
import {
  type Check,
  changedWorkspace,
  crateChecks,
  extensionChecks,
  hasReactorFeature,
  packageName,
  shortErrors,
  type Workspace,
} from "./loopPlan.ts"

const BASE = "main"
const MAX_BUFFER = 256 * 1024 * 1024

export type Target = {
  readonly kind: "extension" | "crate"
  readonly folder: string
  readonly name: string
  readonly reactor: boolean
}

export type Ran = {
  readonly status: number | null
  readonly stdout: string
  readonly stderr: string
  readonly timedOut: boolean
}

export type Failure = {
  readonly label: string
  readonly errors: string
}

export const run = (
  command: string,
  args: readonly string[],
  options: { cwd: string; env: NodeJS.ProcessEnv; timeoutMs?: number },
): Ran => {
  const result = spawnSync(command, [...args], {
    cwd: options.cwd,
    env: options.env,
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
    maxBuffer: MAX_BUFFER,
    timeout: options.timeoutMs,
  })
  return {
    status: result.status,
    stdout: result.stdout ?? "",
    stderr: result.stderr ?? "",
    timedOut: result.error !== undefined && "code" in result.error && result.error.code === "ETIMEDOUT",
  }
}

export const buildEnv = (targetDir: string | null): NodeJS.ProcessEnv => ({
  ...process.env,
  ...(targetDir ? { CARGO_TARGET_DIR: targetDir } : {}),
  CARGO_BUILD_JOBS: process.env.CARGO_BUILD_JOBS ?? "3",
})

export const changedFiles = (root: string): string[] | null => {
  const options = { cwd: root, env: process.env }
  const base = run("git", ["merge-base", BASE, "HEAD"], options)
  if (base.status !== 0) return null
  const tracked = run("git", ["diff", "--name-only", base.stdout.trim()], options)
  const untracked = run("git", ["ls-files", "--others", "--exclude-standard"], options)
  if (tracked.status !== 0 || untracked.status !== 0) return null
  return [...new Set([...tracked.stdout.split("\n"), ...untracked.stdout.split("\n")].filter(Boolean))].sort()
}

const readTarget = (root: string, kind: Target["kind"], folder: string): Target | null => {
  const manifest = path.join(root, folder, "Cargo.toml")
  if (!existsSync(manifest)) return null
  const text = readFileSync(manifest, "utf8")
  const name = packageName(text)
  return name ? { kind, folder, name, reactor: kind === "extension" && hasReactorFeature(text) } : null
}

export const targetsOf = (root: string, workspace: Workspace): Target[] =>
  [
    ...workspace.extensions.map((folder) => readTarget(root, "extension", folder)),
    ...workspace.crates.map((folder) => readTarget(root, "crate", folder)),
  ].filter((target): target is Target => target !== null)

export const changedTargets = (root: string): Target[] | null => {
  const files = changedFiles(root)
  return files === null ? null : targetsOf(root, changedWorkspace(files))
}

export const checksFor = (target: Target): Check[] =>
  target.kind === "extension" ? extensionChecks(target.folder, target.reactor) : crateChecks(target.name)

export const runCheck = (
  root: string,
  env: NodeJS.ProcessEnv,
  check: Check,
  timeoutMs?: number,
): { ran: Ran; failure: Failure | null } => {
  const withFlags = check.rustflags ? { ...env, RUSTFLAGS: check.rustflags } : env
  const ran = run("cargo", [...check.args, "--message-format=json"], { cwd: root, env: withFlags, timeoutMs })
  const failure =
    ran.status === 0 || ran.timedOut ? null : { label: check.label, errors: shortErrors(ran.stdout, ran.stderr) }
  return { ran, failure }
}
