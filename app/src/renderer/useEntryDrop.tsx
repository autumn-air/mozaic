import { useAtomValue } from "@effect/atom-react"
import { type DragEvent, useState } from "react"
import { draggedEntryAtom } from "./atoms.ts"
import type { Point } from "./canvas.ts"
import type { DraggedEntry } from "./entryDrop.ts"

export type Dropped = { readonly entry: DraggedEntry; readonly at: Point; readonly onTabs: boolean }

const overTabs = (event: DragEvent) => event.target instanceof Element && event.target.closest(".tabs") !== null

export const useEntryDrop = (onDropped: (dropped: Dropped) => void) => {
  const entry = useAtomValue(draggedEntryAtom)
  const [at, setAt] = useState<Point | null>(null)

  const target = {
    onDragOver: (event: DragEvent) => {
      if (entry === null) return
      event.preventDefault()
      event.dataTransfer.dropEffect = "copy"
      setAt({ x: event.clientX, y: event.clientY })
    },
    onDragLeave: (event: DragEvent) => {
      if (!(event.relatedTarget instanceof Node && event.currentTarget.contains(event.relatedTarget))) setAt(null)
    },
    onDrop: (event: DragEvent) => {
      if (entry === null) return
      event.preventDefault()
      setAt(null)
      onDropped({ entry, at: { x: event.clientX, y: event.clientY }, onTabs: overTabs(event) })
    },
  }

  const hint =
    entry !== null && at !== null ? (
      <div className="drop-hint" role="status" style={{ left: at.x + 16, top: at.y + 16 }}>
        Drop to open {entry.name}
      </div>
    ) : null

  return { target, hint }
}
