import type { Tone } from "../generated/mozaic_ui.ts"
import type { SetupCheck, SetupFix } from "../main/setup.ts"

export type SetupRow = {
  readonly tone: Tone
  readonly label: string
  readonly detail: string | null
  readonly fix: SetupFix | null
  readonly fixLabel: string | null
}

const OPTIONAL_DETAIL = "Only needed for Make a PR"

export const fixLabel = (fix: SetupFix) => {
  if ("visit" in fix) return "Get it…"
  if (/\bauth login\b/.test(fix.run)) return "Sign in…"
  if (/\bupdate\b/.test(fix.run)) return "Update…"
  return "Install…"
}

export const setupRows = (checks: readonly SetupCheck[]): readonly SetupRow[] =>
  checks.map(({ name, problem, fix, optional }) => ({
    tone: problem === null ? "ok" : optional ? "warn" : "bad",
    label: problem === null ? name : `${name} ${problem}`,
    detail: optional ? OPTIONAL_DETAIL : null,
    fix: problem === null ? null : fix,
    fixLabel: problem === null || fix === null ? null : fixLabel(fix),
  }))

export const stillNeeded = (checks: readonly SetupCheck[]) =>
  checks.filter(({ problem, optional }) => problem !== null && !optional)

export const CHECK_YOUR_SETUP = "Check your setup"
