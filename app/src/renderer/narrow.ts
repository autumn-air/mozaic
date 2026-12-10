import type { Action, Facts, Priority, Table } from "../generated/mozaic_ui.ts"

const STAT_LETTERS = 16
const NARROW_BELOW = 360

export const PANEL_BODIES = ".tp-body, .docked-body, .pane-body, .app-body, .app-popover, .split-list, .split-detail"

export const isNarrow = (width: number) => width > 0 && width < NARROW_BELOW

export const startsClosed = (closed: boolean | null, priority: Priority | null, narrow: boolean) =>
  closed === true || (narrow && priority === "fold")

export const yields = (priority: Priority | null) => priority === "fold" || priority === "drop"

export const leftOut = (priority: Priority | null, narrow: boolean) => narrow && priority === "drop"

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
