import { type CSSProperties, type RefObject, useLayoutEffect, useState } from "react"
import type { Point } from "./canvas.ts"
import { visibleEdges } from "./textMenu.ts"

const EDGE = 4

type Placed = Screen & { readonly availLeft?: number; readonly availTop?: number }

export const edges = () => {
  const shown: Placed = screen
  const { right, bottom } = visibleEdges({
    innerWidth,
    innerHeight,
    outerHeight,
    screenX,
    screenY,
    available: {
      left: shown.availLeft ?? 0,
      top: shown.availTop ?? 0,
      width: shown.availWidth,
      height: shown.availHeight,
    },
  })
  return { right: right - EDGE, bottom: bottom - EDGE }
}

export type Anchor = { readonly left: number; readonly top: number; readonly bottom: number }

type Size = { readonly width: number; readonly height: number }

type Edges = { readonly right: number; readonly bottom: number }

type Aside = { readonly left: number; readonly right: number; readonly top: number }

export type Placement =
  | { readonly at: Point }
  | { readonly below: Anchor }
  | { readonly aside: Aside }
  | { readonly inline: CSSProperties }

const GAP = 4
const LIFT = 5

export const placedAside = (aside: Aside, size: Size, { right, bottom }: Edges): Point => ({
  x: aside.right + GAP + size.width <= right ? aside.right + GAP : Math.max(EDGE, aside.left - GAP - size.width),
  y: Math.max(EDGE, Math.min(aside.top - LIFT, bottom - size.height)),
})

export const anchoredBelow = (anchor: Anchor, size: Size, { right, bottom }: Edges): Point => ({
  x: Math.max(EDGE, Math.min(anchor.left, right - size.width)),
  y:
    anchor.bottom + EDGE + size.height <= bottom
      ? anchor.bottom + EDGE
      : Math.max(EDGE, anchor.top - EDGE - size.height),
})

export const fittedAt = (at: Point, size: Size, { right, bottom }: Edges): Point => ({
  x: Math.max(EDGE, Math.min(at.x, right - size.width)),
  y: at.y + size.height <= bottom ? at.y : Math.max(EDGE, at.y - size.height),
})

const placedAt = (placed: Placement, size: Size, sides: Edges): Point | null => {
  if ("inline" in placed) return null
  if ("aside" in placed) return placedAside(placed.aside, size, sides)
  return "at" in placed ? fittedAt(placed.at, size, sides) : anchoredBelow(placed.below, size, sides)
}

const startAt = (placed: Placement): Point | null => {
  if ("inline" in placed) return null
  if ("aside" in placed) return { x: placed.aside.right + GAP, y: placed.aside.top - LIFT }
  return "at" in placed ? placed.at : { x: placed.below.left, y: placed.below.bottom + EDGE }
}

type Box = { readonly left: number; readonly top: number; readonly right: number; readonly bottom: number }

const pulledIn = (low: number, high: number, limit: number) => {
  if (high > limit) return Math.max(limit - high, EDGE - low)
  return low < EDGE ? EDGE - low : 0
}

export const nudgedInside = (box: Box, { right, bottom }: Edges): Point => ({
  x: pulledIn(box.left, box.right, right),
  y: pulledIn(box.top, box.bottom, bottom),
})

const unshifted = (box: DOMRect, by: Point): Box => ({
  left: box.left - by.x,
  top: box.top - by.y,
  right: box.right - by.x,
  bottom: box.bottom - by.y,
})

const NOT_SHIFTED: Point = { x: 0, y: 0 }

export const usePlaced = (box: RefObject<HTMLElement | null>, placed: Placement): CSSProperties => {
  const [place, setPlace] = useState(() => startAt(placed))
  const [shift, setShift] = useState(NOT_SHIFTED)
  const where = JSON.stringify(placed)
  useLayoutEffect(() => {
    const held = box.current
    if (!held) return
    const spot: Placement = JSON.parse(where)
    const fit = () => {
      const shown = held.getBoundingClientRect()
      if ("inline" in spot) {
        setShift((by) => {
          const next = nudgedInside(unshifted(shown, by), edges())
          return next.x === by.x && next.y === by.y ? by : next
        })
        return
      }
      setPlace(placedAt(spot, shown, edges()))
    }
    fit()
    const watching = new ResizeObserver(fit)
    watching.observe(held)
    return () => watching.disconnect()
  }, [box, where])
  if ("inline" in placed)
    return shift === NOT_SHIFTED ? placed.inline : { ...placed.inline, translate: `${shift.x}px ${shift.y}px` }
  return place === null ? {} : { left: place.x, top: place.y }
}

export const useAnchored = (box: RefObject<HTMLElement | null>, anchor: Anchor | null): CSSProperties => {
  const [place, setPlace] = useState<Point | null>(null)
  const where = anchor === null ? null : JSON.stringify(anchor)
  useLayoutEffect(() => {
    const held = box.current
    if (!held || where === null) return
    const below: Anchor = JSON.parse(where)
    const fit = () => setPlace(anchoredBelow(below, held.getBoundingClientRect(), edges()))
    fit()
    const watching = new ResizeObserver(fit)
    watching.observe(held)
    return () => watching.disconnect()
  }, [box, where])
  if (anchor === null) return {}
  return place === null ? { left: anchor.left, top: anchor.bottom + EDGE } : { left: place.x, top: place.y }
}

export const useFitted = (box: RefObject<HTMLElement | null>, at: Point) => {
  const [place, setPlace] = useState(at)
  useLayoutEffect(() => {
    const shown = box.current?.getBoundingClientRect()
    if (!shown) return
    setPlace(fittedAt(at, shown, edges()))
  }, [box, at])
  return place
}

export const aboveStyle = (
  { left, width, top }: { left: number; width: number; top: number },
  height: number,
): CSSProperties => ({
  left,
  width,
  bottom: height - top + GAP,
})

export const useAbove = (anchor: RefObject<HTMLElement | null>): CSSProperties => {
  const [style, setStyle] = useState<CSSProperties>({ visibility: "hidden" })
  useLayoutEffect(() => {
    let frame = 0
    const follow = () => {
      const held = anchor.current
      if (held) {
        const { left, width, top } = (held.closest(".composer") ?? held).getBoundingClientRect()
        const next = aboveStyle({ left, width, top }, innerHeight)
        setStyle((now) =>
          now.left === next.left && now.width === next.width && now.bottom === next.bottom ? now : next,
        )
      }
      frame = requestAnimationFrame(follow)
    }
    follow()
    return () => cancelAnimationFrame(frame)
  }, [anchor])
  return style
}
