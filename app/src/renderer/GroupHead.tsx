import { useSyncExternalStore } from "react"
import type { PanelMemory } from "./panelMemory.ts"

export const useGroupFolds = (memory: PanelMemory, app: string) => {
  const noted = useSyncExternalStore(memory.subscribe, () => JSON.stringify(memory.recall(app).folds ?? {}))
  const closed: Readonly<Record<string, boolean>> = JSON.parse(noted)
  return {
    closed: (group: string) => closed[group] === true,
    toggle: (group: string) => memory.remember(app, { folds: { [group]: closed[group] !== true } }),
  }
}

export const groupShows = (closed: boolean, searching: boolean) => searching || !closed

type Props = {
  group: string
  count: number
  closed: boolean
  searching: boolean
  onToggle: () => void
}

export function GroupHead({ group, count, closed, searching, onToggle }: Props) {
  const open = groupShows(closed, searching)
  return (
    <span className="listing-head group-head">
      <button type="button" className="group-toggle" aria-expanded={open} onClick={onToggle}>
        <span className="group-caret" aria-hidden="true">
          {open ? "▾" : "▸"}
        </span>
        <b>{group}</b>
        <span className="hint">{count}</span>
      </button>
    </span>
  )
}
