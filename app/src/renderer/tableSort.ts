import type { Table, TypedRow } from "../generated/mozaic_ui.ts"
import type { Sorting } from "./panelMemory.ts"

export type Row = {
  readonly id: string
  readonly typed: TypedRow | null
  readonly texts: readonly string[]
  readonly sortKeys: readonly string[]
}

export const tableRows = ({ rows, cells }: Table): readonly Row[] => {
  if (cells === null || cells.length === 0)
    return rows.map((texts, at) => ({ id: `${at}:${texts[0] ?? ""}`, typed: null, texts, sortKeys: texts }))
  return cells.map((typed, at) => ({
    id: typed.key ?? `${at}:${typed.cells[0]?.text ?? ""}`,
    typed,
    texts: typed.cells.map(({ text }) => text),
    sortKeys: typed.cells.map(({ sort, text }) => sort ?? text),
  }))
}

const NUMBER = /^[+−-]?(\d[\d,]*(\.\d*)?|\.\d+)\s*%?$/

const numberOf = (key: string): number | null => {
  const plain = key.trim()
  if (!NUMBER.test(plain)) return null
  return Number(plain.replace(/[,%\s]/g, "").replace("−", "-"))
}

const byNumber = (keys: readonly string[]) => keys.every((key) => key.trim() === "" || numberOf(key) !== null)

const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" })

export const sortedRows = (rows: readonly Row[], sorting: Sorting | null): readonly Row[] => {
  if (sorting === null) return rows
  const { column, descending } = sorting
  const keyed = (row: Row) => row.sortKeys[column] ?? ""
  const numeric = byNumber(rows.map(keyed))
  const compare = numeric
    ? (a: string, b: string) => (numberOf(a) ?? -Infinity) - (numberOf(b) ?? -Infinity) || 0
    : collator.compare
  return [...rows].sort((a, b) => (descending ? -1 : 1) * compare(keyed(a), keyed(b)))
}

export const nextSorting = (sorting: Sorting | null, column: number): Sorting => ({
  column,
  descending: sorting?.column === column && !sorting.descending,
})

export const numberColumn = (rows: readonly Row[], column: number): boolean =>
  rows.length > 0 && rows.every((row) => row.typed?.cells[column]?.kind === "number")
