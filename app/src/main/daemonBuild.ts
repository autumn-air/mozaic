import fs from "node:fs"
import os from "node:os"
import path from "node:path"

export type DaemonBuild = "debug" | "release" | "debug-then-release"

const BUILDS: readonly DaemonBuild[] = ["debug", "release", "debug-then-release"]

const TABLE = '[extensions."mozaic:devtools"]'

export const settingsFile = (env: NodeJS.ProcessEnv = process.env) =>
  path.join(env.MOZAIC_CONFIG_DIR ?? path.join(os.homedir(), ".config/mozaic"), "settings.toml")

export const parseDaemonBuild = (settings: string): DaemonBuild => {
  const lines = settings.split("\n").map((line) => line.trim())
  const start = lines.indexOf(TABLE)
  if (start === -1) return "debug"
  const table = lines.slice(start + 1)
  const end = table.findIndex((line) => line.startsWith("["))
  const found = (end === -1 ? table : table.slice(0, end))
    .map((line) => /^daemon-build\s*=\s*"([^"]*)"/.exec(line)?.[1])
    .find((value) => value !== undefined)
  return BUILDS.find((build) => build === found) ?? "debug"
}

export const readDaemonBuild = (file: string): DaemonBuild => {
  try {
    return parseDaemonBuild(fs.readFileSync(file, "utf8"))
  } catch {
    return "debug"
  }
}

export type Choice = {
  readonly build: DaemonBuild
  readonly debug: string
  readonly release: string
  readonly releaseBuilt: boolean
  readonly restarting: boolean
}

export const binaryFor = ({ build, debug, release, releaseBuilt, restarting }: Choice) => {
  if (!releaseBuilt) return debug
  if (build === "release") return release
  if (build === "debug-then-release" && restarting) return release
  return debug
}
