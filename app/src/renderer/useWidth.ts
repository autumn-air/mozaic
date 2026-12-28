import { type RefObject, useLayoutEffect, useState } from "react"

export const useWidth = (held: RefObject<HTMLElement | null>, fallback: number) => {
  const [width, setWidth] = useState(fallback)
  useLayoutEffect(() => {
    const box = held.current
    if (box === null) return
    const measure = () => {
      if (box.clientWidth > 0) setWidth(box.clientWidth)
    }
    measure()
    const watching = new ResizeObserver(measure)
    watching.observe(box)
    return () => watching.disconnect()
  }, [held])
  return width
}
