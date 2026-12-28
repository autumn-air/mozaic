import { type KeyboardEvent, useState } from "react"
import { allState, allToggled, NOTHING_TICKED, type Ticked, tickedInOrder, toggledRow } from "./ticking.ts"

export const useTicking = (order: readonly string[]) => {
  const [ticked, setTicked] = useState<Ticked>(NOTHING_TICKED)
  const keys = tickedInOrder(ticked, order)
  const clear = () => setTicked(NOTHING_TICKED)
  return {
    keys,
    has: (key: string) => ticked.keys.has(key),
    state: allState(ticked, order),
    toggle: (key: string, range: boolean) => setTicked((before) => toggledRow(before, order, key, range)),
    toggleAll: () => setTicked((before) => allToggled(before, order)),
    clear,
    onKeyDown: (event: KeyboardEvent) => {
      if (event.key !== "Escape" || keys.length === 0) return
      event.preventDefault()
      event.stopPropagation()
      clear()
    },
  }
}

export type Ticking = ReturnType<typeof useTicking>
