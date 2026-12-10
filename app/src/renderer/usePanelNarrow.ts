import { type RefObject, useLayoutEffect, useState } from "react"
import { isNarrow, PANEL_BODIES } from "./narrow.ts"

const contentWidth = (body: HTMLElement) => {
  const { paddingLeft, paddingRight } = getComputedStyle(body)
  return body.clientWidth - Number.parseFloat(paddingLeft) - Number.parseFloat(paddingRight)
}

export const usePanelNarrow = (held: RefObject<HTMLElement | null>, watching: boolean) => {
  const [narrow, setNarrow] = useState(false)
  useLayoutEffect(() => {
    const body = watching ? held.current?.closest(PANEL_BODIES) : null
    if (!(body instanceof HTMLElement)) return
    setNarrow(isNarrow(contentWidth(body)))
    const observer = new ResizeObserver(([entry]) => {
      if (entry) setNarrow(isNarrow(entry.contentRect.width))
    })
    observer.observe(body)
    return () => observer.disconnect()
  }, [held, watching])
  return narrow
}
