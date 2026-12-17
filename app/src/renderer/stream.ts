import type { StreamDivider, StreamEntry, StreamItem, StreamLayout, Tone } from "../generated/mozaic_ui.ts"

const TONE_WORDS: Readonly<Record<Tone, string>> = {
  ok: "succeeded",
  warn: "warning",
  bad: "failed",
  info: "note",
  idle: "",
}

export const spokenChip = (chip: string, tone: Tone) => (/[\p{L}\p{N}]/u.test(chip) ? null : TONE_WORDS[tone] || null)

export type Noun = { readonly one: string; readonly many: string }

export type Placed<T> = {
  readonly key: string
  readonly at: number
  readonly ended: number
  readonly folder: string | null
  readonly failed: boolean
  readonly stopped: boolean
  readonly flat: boolean
  readonly noun: Noun
  readonly shown: T
}

export type Row<T> =
  | { readonly _tag: "item"; readonly item: Placed<T> }
  | { readonly _tag: "divider"; readonly key: string; readonly at: number; readonly divider: StreamDivider }

export type Source<T> = {
  readonly items: readonly Row<T>[]
  readonly full: boolean
}

export type FromSource = {
  readonly _tag: "entry"
  readonly pkg: string
  readonly entry: StreamEntry
  readonly layout: StreamLayout
}

export const fromSource = (
  pkg: string,
  noun: Noun,
  items: readonly StreamItem[],
  layout: StreamLayout = "cards",
): Row<FromSource>[] =>
  items.map((item) => {
    if (item._tag === "divider") {
      const at = Number(item.startedAt)
      return { _tag: "divider", key: `${pkg}/divider/${at}`, at, divider: item }
    }
    const at = Number(item.startedAt)
    const entry: StreamEntry = item
    return {
      _tag: "item",
      item: {
        key: `${pkg}/${item.id}`,
        at,
        ended: at + Number(item.durationMs ?? 0n),
        folder: item.folder,
        failed: item.tone === "bad",
        stopped: item.tone === "warn",
        flat: layout === "chat",
        noun,
        shown: { _tag: "entry", pkg, entry, layout },
      },
    }
  })

const entriesIn = <T>(source: Source<T>) => source.items.filter((row) => row._tag === "item")

const startOf = <T>(row: Row<T>) => (row._tag === "item" ? row.item.at : row.at)

export const merged = <T>(sources: readonly Source<T>[]): Row<T>[] => {
  const cut = Math.max(
    0,
    ...sources.map((source) =>
      source.full ? Math.min(...entriesIn(source).map((row) => startOf(row))) : Number.NEGATIVE_INFINITY,
    ),
  )
  const rows = sources
    .flatMap((source) => source.items)
    .filter((row) => startOf(row) >= cut)
    .sort((a, b) => startOf(a) - startOf(b) || (a._tag === "divider" ? -1 : 0) - (b._tag === "divider" ? -1 : 0))
  const cleared = rows.findLastIndex((row) => row._tag === "divider" && row.divider.clears)
  return cleared < 0 ? rows : rows.slice(cleared)
}

export const secondsLeft = (until: number, now: number) => Math.max(0, Math.ceil((until - now) / 1000))

export const countdownChip = (until: number, now: number) => {
  const left = secondsLeft(until, now)
  return left > 0 ? `in ${left}s` : "sending"
}

const USER_SIGN = "@"

export const signClass = (sign: string) => (sign === USER_SIGN ? "at" : "at named")
