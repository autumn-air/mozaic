import type { Action, Facts, Table } from "../generated/mozaic_ui.ts"

const STAT_LETTERS = 16

export const foldedAfterFirst = (primary: Action | null, actions: readonly Action[]): readonly Action[] =>
  (primary === null ? actions : [primary, ...actions]).slice(1)

export const statLine = ({ facts, rows }: Facts) =>
  rows !== true &&
  facts.length > 0 &&
  facts.every(
    ({ value, quoted, detail, was, change }) =>
      value.length <= STAT_LETTERS && quoted !== true && detail === null && was === null && change === null,
  )

const NUMBER = /^[+−-]?[\d.,]+\s*%?$/

const readsAsName = (cell: string | undefined) => cell !== undefined && cell.trim() !== "" && !NUMBER.test(cell.trim())

export const tableCards = ({ columns, rows }: Table) => {
  const cards = columns.length > 1 && rows.length > 0 && rows.every((row) => readsAsName(row[0]))
  return { cards, labelled: cards && columns.length > 2 }
}
