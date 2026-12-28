import { useSyncExternalStore } from "react"
import type { SortOrder } from "../generated/mozaic_ui.ts"
import { type PanelMemory, panelMemory, type Sorting } from "./panelMemory.ts"

export const tableSorts: PanelMemory = panelMemory(localStorage, "mozaic-table-sorts")

addEventListener("pagehide", tableSorts.flush)

addEventListener("beforeunload", tableSorts.flush)

const SORT = "sort"

export const useSorting = (table: string, opens: SortOrder | null) => {
  const noted = useSyncExternalStore(tableSorts.subscribe, () =>
    JSON.stringify(tableSorts.recall(table).sorts?.[SORT] ?? null),
  )
  const sorting: Sorting | null = (JSON.parse(noted) as Sorting | null) ?? opens
  return { sorting, sort: (next: Sorting) => tableSorts.remember(table, { sorts: { [SORT]: next } }) }
}
