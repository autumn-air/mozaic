import type { Block, Graph } from "../generated/mozaic_ui.ts"
import {
  APART,
  type Arrow,
  arrowKey,
  type Laid,
  labelsFor,
  laidOut,
  type Measure,
  NODE,
  nodeWidth,
  opposite,
  type Point,
  type Rect,
  type Route,
  route,
  sideRoute,
} from "./graph.ts"

export const FRAME_PAD = 12
export const NAME_H = 24

type Placeable = { readonly id: string; readonly at?: Point | null | undefined }

export type Diagram = Laid & { readonly box: Rect }

const middle = (rect: Rect): Point => ({ x: rect.x + rect.w / 2, y: rect.y + rect.h / 2 })

const below = (from: Rect, to: Rect) => to.y >= from.y + from.h

const above = (from: Rect, to: Rect) => to.y + to.h <= from.y

export const directRoute = (from: Rect, to: Rect, apart = false): Route => {
  const [start, end] = [middle(from), middle(to)]
  const forward = below(from, to) || (!above(from, to) && end.x >= start.x)
  const shift = apart ? (forward ? -APART : APART) : 0
  if (below(from, to))
    return route([
      { x: start.x + shift, y: from.y + from.h },
      { x: end.x + shift, y: to.y },
    ])
  if (above(from, to))
    return route([
      { x: start.x + shift, y: from.y },
      { x: end.x + shift, y: to.y + to.h },
    ])
  const right = end.x >= start.x
  return sideRoute(
    { x: right ? from.x + from.w : from.x, y: start.y + shift },
    { x: right ? to.x : to.x + to.w, y: end.y + shift },
  )
}

export const boundsOf = (rects: readonly Rect[]): Rect => {
  if (rects.length === 0) return { x: 0, y: 0, w: 0, h: 0 }
  const left = Math.min(...rects.map((rect) => rect.x))
  const top = Math.min(...rects.map((rect) => rect.y))
  const right = Math.max(...rects.map((rect) => rect.x + rect.w))
  const bottom = Math.max(...rects.map((rect) => rect.y + rect.h))
  return { x: left, y: top, w: right - left, h: bottom - top }
}

export const placedDiagram = (
  nodes: readonly Placeable[],
  arrows: readonly Arrow[],
  widths: ReadonlyMap<string, number> = new Map(),
): Diagram => {
  const laid = laidOut(
    nodes.map((node) => node.id),
    arrows,
    widths,
  )
  const fixed = new Map(nodes.flatMap((node) => (node.at ? [[node.id, { x: node.at.x, y: node.at.y }] as const] : [])))
  const at = new Map([...laid.at].map(([id, point]) => [id, fixed.get(id) ?? point]))
  const rectOf = (id: string): Rect | undefined => {
    const point = at.get(id)
    return point && { ...point, w: widths.get(id) ?? NODE.w, h: NODE.h }
  }
  const rects = [...at.keys()].flatMap((id) => rectOf(id) ?? [])
  if (fixed.size === 0) return { ...laid, box: boundsOf([...rects, ...laid.labels.values()]) }
  const keys = new Set(arrows.map(arrowKey))
  const paths = new Map(laid.paths)
  const samples = new Map(laid.samples)
  for (const arrow of arrows) {
    if (!fixed.has(arrow.from) && !fixed.has(arrow.to)) continue
    const [from, to] = [rectOf(arrow.from), rectOf(arrow.to)]
    if (!from || !to || arrow.from === arrow.to) continue
    const found = directRoute(from, to, opposite(arrow, keys))
    paths.set(arrowKey(arrow), found.d)
    samples.set(arrowKey(arrow), found.samples)
  }
  const labels = labelsFor(arrows, samples, rects)
  const box = boundsOf([...rects, ...labels.values()])
  return {
    at,
    paths,
    samples,
    labels,
    width: Math.max(1, box.x + box.w),
    height: Math.max(1, box.y + box.h),
    box,
  }
}

export const framed = (box: Rect): Rect => ({
  x: box.x,
  y: box.y,
  w: box.w + 2 * FRAME_PAD,
  h: box.h + 2 * FRAME_PAD + NAME_H,
})

export const namePart = (box: Rect): Point => ({ x: box.x, y: box.y })

export const framePart = (box: Rect): Rect => ({
  x: box.x,
  y: box.y + NAME_H,
  w: box.w + 2 * FRAME_PAD,
  h: box.h + 2 * FRAME_PAD,
})

export const onCanvas = (origin: Point, box: Rect): Rect => {
  const frame = framed(box)
  return { ...frame, x: origin.x + frame.x, y: origin.y + frame.y }
}

export const graphIn = (blocks: readonly Block[]): Graph | undefined =>
  blocks.find((block): block is Extract<Block, { _tag: "graph" }> => block._tag === "graph")

export const drawnSize = (blocks: readonly Block[], measure?: Measure): { readonly w: number; readonly h: number } => {
  const graph = graphIn(blocks)
  const widths = new Map(graph?.nodes.map((node) => [node.id, nodeWidth(node, measure)]) ?? [])
  const { box } = placedDiagram(graph?.nodes ?? [], graph?.edges ?? [], widths)
  const { w, h } = framed(box)
  return { w, h }
}

export const shiftedBy = (at: Point, by: Point, zoom: number): Point => ({
  x: Math.round(at.x + by.x / zoom),
  y: Math.round(at.y + by.y / zoom),
})
