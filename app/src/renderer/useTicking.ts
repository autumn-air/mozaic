import { type KeyboardEvent, useState } from "react"
import { allState, allToggled, NOTHING_TICKED, type Ticked, tickedInOrder, toggledRow } from "./ticking.ts"

export const useTicking = (order: readonly string[], off = false) => {
  const [ticked, setTicked] = useState<Ticked>(NOTHING_TICKED)
  if (off && ticked !== NOTHING_TICKED) setTicked(NOTHING_TICKED)
  const keys = tickedInOrder(ticked, order)
  const clear = () => setTicked(NOTHING_TICKED)
  return {
    keys,
    has: (key: string) => ticked.keys.has(key),
    state: allState(ticked, order),
    toggle: (key: string, range: boolean) => setTicked((before) => toggledRow(before, order, key, range)),
    toggleAll: () => setTicked((before) => allToggled(before, order)),
    clear,
    escapes:
      keys.length === 0
        ? {}
        : {
            "data-takes-escape": true,
            onKeyDown: (event: KeyboardEvent) => {
              if (event.key !== "Escape") return
              event.preventDefault()
              event.stopPropagation()
              clear()
            },
          },
  }
}

export type Ticking = ReturnType<typeof useTicking>
