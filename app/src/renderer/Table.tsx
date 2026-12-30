import { useContext } from "react"
import type { Action, Table } from "../generated/mozaic_ui.ts"
import { ActionNotes } from "./actionNotes.ts"
import { BulkBar } from "./BulkBar.tsx"
import { tableCards } from "./narrow.ts"
import { RowActions } from "./RowActions.tsx"
import { SelectButton } from "./SelectButton.tsx"
import { TickBox } from "./TickBox.tsx"
import { CellContent } from "./TypedCell.tsx"
import { nextSorting, numberColumn, type Row, sortedRows, tableRows } from "./tableSort.ts"
import { useSorting } from "./tableSorts.ts"
import type { Selecting } from "./useSelecting.ts"
import { useTicking } from "./useTicking.ts"

type Props = {
  table: Table
  memory: string
  onAct: (action: Action) => unknown
  selecting?: Selecting | undefined
}

const classes = (...names: readonly (string | false)[]) => names.filter(Boolean).join(" ")

const ARIA_SORT = { true: "descending", false: "ascending" } as const

export function TableView({ table, memory, onAct, selecting }: Props) {
  const rows = tableRows(table)
  const { cards, labelled } = tableCards({ ...table, rows: rows.map(({ texts }) => texts) })
  const sortable = new Set(table.sortable ?? [])
  const { sorting, sort } = useSorting(memory, table.sorted)
  const shown = sortedRows(rows, sorting)
  const waits = table.selectable?.onRequest === true
  const selectable = waits && selecting?.on !== true ? null : table.selectable
  const keys = selectable === null ? [] : shown.flatMap(({ typed }) => (typed?.key ? [typed.key] : []))
  const ticking = useTicking(keys, selectable === null)
  const acting = rows.some(({ typed }) => (typed?.actions.length ?? 0) > 0)
  const numbers = table.columns.map((_, at) => numberColumn(rows, at))
  const notes = useContext(ActionNotes)

  const cell = (row: Row, value: string, at: number) => {
    const typed = row.typed?.cells[at]
    return (
      <td key={`${at}:${value}`} data-label={table.columns[at]} className={classes(numbers[at] === true && "number")}>
        {typed === undefined ? value : <CellContent cell={typed} onAct={onAct} />}
      </td>
    )
  }

  const heading = (column: string, at: number) => {
    const sorted = sorting?.column === at ? sorting : null
    return (
      <th
        key={`${at}:${column}`}
        scope="col"
        className={classes(numbers[at] === true && "number", sortable.has(at) && "sorts")}
        aria-sort={sorted === null ? undefined : ARIA_SORT[`${sorted.descending}`]}
      >
        {sortable.has(at) ? (
          <button type="button" className="kit-sort" onClick={() => sort(nextSorting(sorting, at))}>
            {column}
            <span className="kit-sort-mark" aria-hidden="true">
              {sorted === null ? "" : sorted.descending ? "▼" : "▲"}
            </span>
          </button>
        ) : (
          column
        )}
      </th>
    )
  }

  const frame = (
    <div className="kit-table-frame">
      <table
        className={classes("kit-table", cards && "cards", labelled && "labelled", sortable.size > 0 && "sortable")}
      >
        <thead>
          <tr>
            {selectable !== null && (
              <th scope="col" className="tick">
                <span className="kit-hidden">Selected</span>
              </th>
            )}
            {table.columns.map(heading)}
            {acting && (
              <th scope="col" className="actions">
                <span className="kit-hidden">Actions</span>
              </th>
            )}
          </tr>
        </thead>
        <tbody>
          {shown.map((row) => (
            <tr key={row.id} data-ticked={(row.typed?.key && ticking.has(row.typed.key)) || undefined}>
              {selectable !== null && (
                <td className="tick">
                  {row.typed?.key && <TickBox ticking={ticking} name={row.typed.key} label={row.texts[0] ?? ""} />}
                </td>
              )}
              {row.texts.map((value, at) => cell(row, value, at))}
              {acting && (
                <td className="actions">
                  <RowActions actions={row.typed?.actions ?? []} row={row.texts[0] ?? ""} onAct={onAct} />
                </td>
              )}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )

  const select = waits && selecting !== undefined && !selecting.headed && <SelectButton selecting={selecting} />
  if (selectable === null)
    return select ? (
      <>
        {select}
        {frame}
      </>
    ) : (
      frame
    )
  return (
    <fieldset className="kit-ticking" {...(waits ? {} : ticking.escapes)}>
      {select}
      <BulkBar
        bulk={selectable}
        ticking={ticking}
        onSend={onAct}
        onSent={waits ? selecting?.leave : undefined}
        focused={waits}
      />
      {notes(selectable.actions)}
      {frame}
    </fieldset>
  )
}
