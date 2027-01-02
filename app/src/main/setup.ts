import { execFile } from "node:child_process"

export type SetupFix = { readonly run: string } | { readonly visit: string }

export type SetupCheck = {
  readonly name: string
  readonly problem: string | null
  readonly fix: SetupFix | null
  readonly optional: boolean
}

export type Setup =
  | { readonly checks: readonly SetupCheck[]; readonly failed?: undefined }
  | { readonly failed: string; readonly checks?: undefined }

const SETUP_TIMEOUT_MS = 30_000

const isFix = (value: unknown): value is SetupFix =>
  typeof value === "object" &&
  value !== null &&
  (typeof (value as { run?: unknown }).run === "string" || typeof (value as { visit?: unknown }).visit === "string")

const isCheck = (value: unknown): value is SetupCheck => {
  if (typeof value !== "object" || value === null) return false
  const { name, problem, fix, optional } = value as Record<string, unknown>
  return (
    typeof name === "string" &&
    (problem === null || typeof problem === "string") &&
    (fix === null || isFix(fix)) &&
    typeof optional === "boolean"
  )
}

export const parseSetup = (text: string): readonly SetupCheck[] | null => {
  const line = text
    .split("\n")
    .map((each) => each.trim())
    .findLast((each) => each.startsWith("["))
  if (line === undefined) return null
  try {
    const parsed: unknown = JSON.parse(line)
    return Array.isArray(parsed) && parsed.every(isCheck) ? parsed : null
  } catch {
    return null
  }
}

const quoted = (word: string) => `'${word.replaceAll("'", `'\\''`)}'`

export const setupCommand = (mozaic: string) => `${quoted(mozaic)} doctor --setup --json`

export const lookAtSetup = (mozaic: string, env: NodeJS.ProcessEnv): Promise<Setup> =>
  new Promise((resolve) => {
    execFile(
      "/bin/zsh",
      ["-lic", setupCommand(mozaic)],
      { timeout: SETUP_TIMEOUT_MS, encoding: "utf8", env },
      (error, stdout) => {
        const checks = parseSetup(stdout)
        if (checks !== null) return resolve({ checks })
        resolve({ failed: error ? error.message : "mozaic doctor said nothing about your setup" })
      },
    )
  })
