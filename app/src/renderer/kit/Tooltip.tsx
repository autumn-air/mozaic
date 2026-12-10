import { useEffect, useLayoutEffect, useRef, useState } from "react"
import { createPortal } from "react-dom"
import { edges } from "../fitted.ts"
import { overlayHost } from "../overlays.ts"
import { delayFor, placedTip } from "./tooltipTiming.ts"

type Rect = { readonly left: number; readonly top: number; readonly right: number; readonly bottom: number }

type Shown = { readonly text: string; readonly target: Rect }

type Point = { readonly x: number; readonly y: number }

const tipped = (from: EventTarget | null) => (from instanceof Element ? from.closest<HTMLElement>("[data-tip]") : null)

const focusVisible = (element: EventTarget | null) => {
  if (!(element instanceof Element)) return false
  try {
    return element.matches(":focus-visible")
  } catch {
    return false
  }
}

const cut = (element: Element) => element.scrollWidth > element.clientWidth + 1

const shownInFull = (target: HTMLElement, text: string) =>
  target.textContent?.trim() === text && !cut(target) && ![...target.querySelectorAll("*")].some(cut)

const rectOf = (element: Element): Rect => {
  const { left, top, right, bottom } = element.getBoundingClientRect()
  return { left, top, right, bottom }
}

const useTipped = () => {
  const [shown, setShown] = useState<Shown | null>(null)
  useEffect(() => {
    let current: HTMLElement | null = null
    let timer: ReturnType<typeof setTimeout> | undefined
    let visible = false
    let hiddenAt = Number.NEGATIVE_INFINITY

    const hide = () => {
      clearTimeout(timer)
      timer = undefined
      current = null
      if (visible) hiddenAt = performance.now()
      visible = false
      setShown(null)
    }

    const show = (target: HTMLElement) => {
      const text = target.dataset.tip
      if (!target.isConnected || !text || shownInFull(target, text)) return hide()
      visible = true
      setShown({ text, target: rectOf(target) })
    }

    const scheduled = (target: HTMLElement, how: "hover" | "focus") => {
      hide()
      current = target
      const wait = delayFor(how, performance.now(), hiddenAt)
      if (wait === 0) show(target)
      else timer = setTimeout(() => show(target), wait)
    }

    const over = (event: Event) => {
      const target = tipped(event.target)
      if (target === current) return
      if (target === null) hide()
      else scheduled(target, "hover")
    }

    const out = (event: Event) => {
      const into = event instanceof MouseEvent ? event.relatedTarget : null
      if (current !== null && !(into instanceof Node && current.contains(into))) hide()
    }

    const focused = (event: Event) => {
      const target = tipped(event.target)
      if (target !== null && focusVisible(event.target)) scheduled(target, "focus")
    }

    const blurred = (event: Event) => {
      if (current !== null && event.target instanceof Node && current.contains(event.target)) hide()
    }

    const keyed = (event: KeyboardEvent) => {
      if (event.key === "Escape" && current !== null) hide()
    }

    const listened: readonly [string, (event: Event) => void][] = [
      ["pointerover", over],
      ["pointerout", out],
      ["focusin", focused],
      ["focusout", blurred],
      ["keydown", keyed as (event: Event) => void],
      ["pointerdown", hide],
      ["wheel", hide],
    ]
    for (const [type, heard] of listened) addEventListener(type, heard, true)
    return () => {
      clearTimeout(timer)
      for (const [type, heard] of listened) removeEventListener(type, heard, true)
    }
  }, [])
  return shown
}

export function TooltipHost() {
  const shown = useTipped()
  const bubble = useRef<HTMLDivElement>(null)
  const [place, setPlace] = useState<Point | null>(null)

  useLayoutEffect(() => {
    const held = bubble.current
    if (shown === null || held === null) return
    setPlace(placedTip(shown.target, held.getBoundingClientRect(), edges()))
  }, [shown])

  if (shown === null) return null
  return createPortal(
    <div className="overlay" data-layer="tooltip">
      <div
        ref={bubble}
        className="kit-tooltip"
        role="tooltip"
        style={place === null ? { visibility: "hidden" } : { left: place.x, top: place.y }}
      >
        {shown.text}
      </div>
    </div>,
    overlayHost(),
  )
}
