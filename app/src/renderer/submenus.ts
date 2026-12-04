import { useEffect, useMemo, useRef } from "react"
import type { Point } from "./canvas.ts"

type Box = { readonly left: number; readonly right: number; readonly top: number; readonly bottom: number }

const SLACK = 4
const KEPT = 6
const AIM_MS = 300

export const aimsAt = (from: Point, to: Point, box: Box) => {
  const edge = box.left >= from.x ? box.left : box.right
  const reach = edge - from.x
  const moved = to.x - from.x
  if (reach === 0 || moved === 0 || Math.sign(moved) !== Math.sign(reach)) return false
  const along = Math.min(1, moved / reach)
  const top = from.y + (box.top - from.y) * along - SLACK
  const bottom = from.y + (box.bottom - from.y) * along + SLACK
  return to.y >= top && to.y <= bottom
}

export const useSubmenuAim = () => {
  const moves = useRef<readonly Point[]>([])
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined)

  useEffect(() => {
    const moved = (event: PointerEvent) => {
      moves.current = [...moves.current.slice(1 - KEPT), { x: event.clientX, y: event.clientY }]
    }
    addEventListener("pointermove", moved, true)
    return () => {
      removeEventListener("pointermove", moved, true)
      clearTimeout(timer.current)
    }
  }, [])

  return useMemo(() => {
    const aimed = (sub: Element | null | undefined) => {
      const [from] = moves.current
      const to = moves.current.at(-1)
      return sub != null && from !== undefined && to !== undefined && aimsAt(from, to, sub.getBoundingClientRect())
    }
    const stay = () => clearTimeout(timer.current)
    const leave = (sub: Element | null | undefined, then: () => void) => {
      stay()
      if (aimed(sub)) timer.current = setTimeout(then, AIM_MS)
      else then()
    }
    return { leave, stay }
  }, [])
}
