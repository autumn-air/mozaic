import { type KeyboardEvent, useRef, useState } from "react"
import type { Block } from "../generated/mozaic_ui.ts"

export const waitsForSelect = (block: Block | undefined): boolean =>
  (block?._tag === "listing" || block?._tag === "table") && block.selectable?.onRequest === true

export type Selecting = {
  readonly on: boolean
  readonly headed: boolean
  readonly button: (element: HTMLButtonElement | null) => void
  readonly start: () => void
  readonly leave: () => void
}

export const useSelecting = (blocks: readonly Block[]) => {
  const [at, setAt] = useState<number | null>(null)
  const buttons = useRef(new Map<number, HTMLButtonElement>())
  const root = useRef<HTMLDivElement>(null)
  if (at !== null && !waitsForSelect(blocks[at])) setAt(null)
  const leave = (list: number) => {
    setAt(null)
    queueMicrotask(() => (buttons.current.get(list) ?? root.current)?.focus())
  }
  const escapes =
    at === null
      ? {}
      : {
          "data-takes-escape": true,
          onKeyDown: (event: KeyboardEvent) => {
            if (event.key !== "Escape") return
            event.preventDefault()
            event.stopPropagation()
            leave(at)
          },
        }
  const of = (list: number): Selecting => {
    return {
      on: at === list,
      headed: blocks[list - 1]?._tag === "section",
      button: (element) => {
        if (element) buttons.current.set(list, element)
        else buttons.current.delete(list)
      },
      start: () => setAt(list),
      leave: () => leave(list),
    }
  }
  return { root, escapes, of }
}
