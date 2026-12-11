import type { FoldedRun, Step, Steps, Tone } from "../generated/mozaic_ui.ts"
import type { Answered } from "./atoms.ts"
import type { Emphasis } from "./kit/Button.tsx"

export type RunShown = { readonly steps: readonly Step[]; readonly leftOut: number }

export const runShown = (
  items: readonly Step[],
  folded: FoldedRun,
  all: Answered<readonly Step[]> | undefined,
): RunShown => {
  if (all === undefined || !("value" in all)) return { steps: items, leftOut: 0 }
  return { steps: all.value, leftOut: Math.max(0, folded.count - all.value.length) }
}

export const leftOutLine = (leftOut: number, steps: Steps) =>
  `${leftOut.toLocaleString("en-US")} earlier ${leftOut === 1 ? steps.one : steps.many} not shown`

export const answerEmphasis = (tone: Tone): Emphasis => {
  if (tone === "ok") return "primary"
  if (tone === "bad" || tone === "warn") return "quiet"
  return "secondary"
}
