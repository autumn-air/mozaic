import type { Block, RunState, Tone } from "../generated/mozaic_ui.ts"
import { heldAfter } from "./cards.ts"

export const foldedAfter = (section: { readonly folds: number | null }, blocks: readonly Block[], at: number) =>
  section.folds === null ? 0 : heldAfter({ holds: section.folds }, blocks, at)

const titleOf = (block: Block | undefined) => (block?._tag === "section" ? block.title : undefined)

export const sectionOccurrence = (blocks: readonly Block[], at: number) => {
  const title = titleOf(blocks[at])
  return blocks.slice(0, at).filter((block) => titleOf(block) === title).length
}

export const sectionKey = (title: string, occurrence: number) =>
  occurrence === 0 ? `section:${title}` : `section:${title}#${occurrence}`

export const sectionRole = (depth: number) => (depth === 0 ? "role-section" : "role-subsection")

export const CHECK_STATES: Readonly<Record<Tone, RunState>> = {
  ok: "done",
  bad: "failed",
  warn: "waiting",
  info: "working",
  idle: "idle",
}
