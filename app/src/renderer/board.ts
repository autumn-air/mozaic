import type { BoardColumn } from "../generated/mozaic_ui.ts"
import { SWATCHES } from "./swatches.ts"

export const initials = (name: string) =>
  name
    .split(/\s+/)
    .map((word) => word.replace(/[^\p{L}\p{N}]/gu, ""))
    .filter((word) => word !== "")
    .slice(0, 2)
    .map((word) => word.charAt(0).toUpperCase())
    .join("")

export const personColor = (name: string) => {
  let hash = 0
  for (const char of name) hash = (hash * 31 + (char.codePointAt(0) ?? 0)) >>> 0
  return SWATCHES[hash % SWATCHES.length] ?? "accent"
}

export const counted = ({ cards, total }: BoardColumn) =>
  total !== null && total > cards.length ? `${cards.length} of ${total}` : String(cards.length)

export const moved = (card: string, column: string, before: string | null) => JSON.stringify({ card, column, before })

export const staysPut = (column: BoardColumn, card: string, before: string | null) => {
  const keys = column.cards.map(({ key }) => key)
  const at = keys.indexOf(card)
  if (at < 0) return false
  return before === null ? at === keys.length - 1 : keys[at + 1] === before
}
