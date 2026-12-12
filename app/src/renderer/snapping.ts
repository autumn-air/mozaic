import type { Rect } from "./canvas.ts"

export const SNAP_DISTANCE = 8

export type Guide = { readonly axis: "x" | "y"; readonly at: number; readonly from: number; readonly to: number }

export type Snapped = { readonly rect: Rect; readonly guides: readonly Guide[] }

type Span = { readonly start: number; readonly size: number }

const spanOf = (rect: Rect, axis: "x" | "y"): Span =>
  axis === "x" ? { start: rect.x, size: rect.w } : { start: rect.y, size: rect.h }

const withSpan = (rect: Rect, axis: "x" | "y", { start, size }: Span): Rect =>
  axis === "x" ? { ...rect, x: start, w: size } : { ...rect, y: start, h: size }

const closest = (found: readonly number[]) => found.reduce((best, now) => (Math.abs(now) < Math.abs(best) ? now : best))

const shifts = (edges: readonly number[], targets: readonly number[], within: number) =>
  edges.flatMap((edge) => targets.map((target) => target - edge)).filter((by) => Math.abs(by) <= within)

const snapSpan = (now: Span, was: Span, others: readonly Span[], within: number): Span => {
  if (now.start === was.start && now.size === was.size) return now
  const moves = now.size === was.size
  const edges = (span: Span) => [span.start, span.start + span.size]
  const targets = others.flatMap(edges)
  if (moves) {
    const found = shifts(edges(now), targets, within)
    return found.length === 0 ? now : { start: now.start + closest(found), size: now.size }
  }
  const startMoved = now.start !== was.start
  const endMoved = now.start + now.size !== was.start + was.size
  const end = now.start + now.size
  const starts = startMoved ? shifts([now.start], [...targets, ...others.map((other) => end - other.size)], within) : []
  const ends = endMoved ? shifts([end], [...targets, ...others.map((other) => now.start + other.size)], within) : []
  const startBy = starts.length === 0 ? 0 : closest(starts)
  const endBy = ends.length === 0 ? 0 : closest(ends)
  return { start: now.start + startBy, size: now.size - startBy + endBy }
}

const guidesOn = (axis: "x" | "y", rect: Rect, others: readonly Rect[]): readonly Guide[] => {
  const across = axis === "x" ? "y" : "x"
  const edges = (box: Rect) => {
    const { start, size } = spanOf(box, axis)
    return [start, start + size]
  }
  return edges(rect).flatMap((at) =>
    others
      .filter((other) => edges(other).some((edge) => Math.abs(edge - at) < 0.01))
      .map((other) => {
        const [mine, theirs] = [spanOf(rect, across), spanOf(other, across)]
        return {
          axis,
          at,
          from: Math.min(mine.start, theirs.start),
          to: Math.max(mine.start + mine.size, theirs.start + theirs.size),
        }
      }),
  )
}

export const snapRect = (now: Rect, was: Rect, others: readonly Rect[], zoom: number): Snapped => {
  const within = SNAP_DISTANCE / zoom
  const spans = (axis: "x" | "y") => others.map((other) => spanOf(other, axis))
  const horizontal = withSpan(now, "x", snapSpan(spanOf(now, "x"), spanOf(was, "x"), spans("x"), within))
  const rect = withSpan(horizontal, "y", snapSpan(spanOf(horizontal, "y"), spanOf(was, "y"), spans("y"), within))
  return { rect, guides: [...guidesOn("x", rect, others), ...guidesOn("y", rect, others)] }
}

export const unsnapped = (rect: Rect): Snapped => ({ rect, guides: [] })
