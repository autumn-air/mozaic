import { spawnSync } from "node:child_process"
import { existsSync, readdirSync, realpathSync, statSync } from "node:fs"
import os from "node:os"
import path from "node:path"
import { needsBuilding, niced } from "./deployPlan.ts"

export type Yours = {
  readonly name: string
  readonly folder: string
}

export type YoursBuilt = {
  readonly succeeded: boolean
  readonly said: string
}

export const yoursDirectory = (env: NodeJS.ProcessEnv = process.env) =>
  path.join(env.MOZAIC_CONFIG_DIR ?? path.join(os.homedir(), ".config/mozaic"), "extensions")

export const listYours = (directory: string): Yours[] => {
  if (!existsSync(directory)) return []
  return readdirSync(directory)
    .filter((name) => !name.startsWith(".") && existsSync(path.join(directory, name, "mozaic.toml")))
    .sort()
    .map((name) => ({ name, folder: realpathSync(path.join(directory, name)) }))
}

export const buildYours = (mozaic: string, sdk: string, folder: string): YoursBuilt => {
  const ran = spawnSync(...niced(mozaic, ["build", folder]), {
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
    env: { ...process.env, MOZAIC_SDK: sdk },
  })
  const output = `${ran.stdout ?? ""}${ran.stderr ?? ""}`.trim().split("\n")
  return { succeeded: ran.status === 0, said: output.slice(-3).join(" | ") }
}

const BUILDING = ".building"
const OUTPUTS = ["folds.wasm", "reactor.wasm"]

const gitIn = (folder: string, args: readonly string[]) => {
  const ran = spawnSync("git", args, { cwd: folder, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] })
  return ran.status === 0 ? ran.stdout : null
}

export const headOf = (folder: string) => gitIn(folder, ["rev-parse", "HEAD"])?.trim() || null

const modifiedAt = (file: string) => {
  try {
    return statSync(file).mtimeMs
  } catch {
    return null
  }
}

const builtAt = (folder: string) => {
  const times = OUTPUTS.map((output) => modifiedAt(path.join(folder, output))).filter((time) => time !== null)
  return times.length === 0 ? null : Math.min(...times)
}

const newestFileAt = (folder: string) => {
  const tracked = (gitIn(folder, ["ls-files", "-z"])?.split("\0").filter(Boolean) ?? []).filter(
    (file) => !OUTPUTS.includes(file),
  )
  const times = tracked.map((file) => modifiedAt(path.join(folder, file))).filter((time) => time !== null)
  return times.length === 0 ? null : Math.max(...times)
}

export const stillBuilt = (folder: string) =>
  existsSync(path.join(folder, BUILDING)) || !needsBuilding(builtAt(folder), newestFileAt(folder))
