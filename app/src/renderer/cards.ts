import type { Block, Tone } from "../generated/mozaic_ui.ts"

export const heldAfter = (card: { readonly holds: number }, blocks: readonly Block[], at: number) =>
  Math.max(0, Math.min(card.holds, blocks.length - at - 1))

export const heldBy = (block: Block, blocks: readonly Block[], at: number) =>
  block._tag === "card" || block._tag === "group" ? heldAfter(block, blocks, at) : 0

export const onRail = (block: Block) => (block._tag === "card" && block.rail) || block._tag === "event"

export const EVENT_MARKS: Readonly<Record<Tone, string>> = { ok: "✓", bad: "✕", warn: "?", info: "•", idle: "○" }
