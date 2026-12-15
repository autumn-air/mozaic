import { spawnSync } from "node:child_process"
import { existsSync, readdirSync, realpathSync } from "node:fs"
import os from "node:os"
import path from "node:path"
import { niced } from "./deployPlan.ts"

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
