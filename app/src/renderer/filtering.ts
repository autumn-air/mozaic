import type { BoardCard, Filter, ListEntry, Tone } from "../generated/mozaic_ui.ts"

export type Narrowing = { readonly text: string; readonly tag: string | null }

export type Narrowable = { readonly said: readonly string[]; readonly tags: readonly string[] }

export const EVERYTHING: Narrowing = { text: "", tag: null }

export const ofEntry = (entry: ListEntry): Narrowable => ({
  said: [entry.row.label, entry.row.detail ?? ""],
  tags: entry.tags,
})

export const ofCard = (card: BoardCard): Narrowable => ({
  said: [card.title, card.kind ?? "", ...card.people],
  tags: card.tags,
})

const says = ({ said }: Narrowable, text: string) => {
  const wanted = text.trim().toLowerCase()
  return wanted === "" || said.some((each) => each.toLowerCase().includes(wanted))
}

export const kept =
  ({ text, tag }: Narrowing) =>
  (shown: Narrowable) =>
    says(shown, text) && (tag === null || shown.tags.includes(tag))

export type Counted = {
  readonly label: string
  readonly tag: string | null
  readonly count: number
  readonly tone: Tone | null
}

export const counted = (filter: Filter, shown: readonly Narrowable[], text: string): readonly Counted[] => {
  const said = shown.filter((each) => says(each, text))
  return [
    { label: "All", tag: null, count: said.length, tone: null },
    ...filter.chips.map(({ label, tag, tone }) => ({
      label,
      tag,
      count: said.filter((each) => each.tags.includes(tag)).length,
      tone,
    })),
  ]
}
