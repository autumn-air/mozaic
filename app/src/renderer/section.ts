import type { Block, RunState, Tone } from "../generated/mozaic_ui.ts"
import { heldAfter } from "./cards.ts"

export const foldedAfter = (section: { readonly folds: number | null }, blocks: readonly Block[], at: number) =>
  section.folds === null ? 0 : heldAfter({ holds: section.folds }, blocks, at)

export const CHECK_STATES: Readonly<Record<Tone, RunState>> = {
  ok: "done",
  bad: "failed",
  warn: "waiting",
  info: "working",
  idle: "idle",
}
