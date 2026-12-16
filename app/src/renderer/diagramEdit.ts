import type { NodeShape } from "../generated/mozaic_ui.ts"
import type { Point, Rect } from "./canvas.ts"
import { NODE } from "./graph.ts"

export type Link = { readonly from: string; readonly to: string }

export type Renaming = { readonly node: string } | { readonly arrow: Link }

export type Linking = { readonly from: string; readonly start: Point; readonly to: Point }

export type Side = "top" | "right" | "bottom" | "left"

export const BAR_GAP = 10

export const ARROW_BAR_GAP = 8

export const dotsOf = ({ x, y, w, h }: Rect): readonly { readonly side: Side; readonly at: Point }[] => [
  { side: "top", at: { x: x + w / 2, y } },
  { side: "right", at: { x: x + w, y: y + h / 2 } },
  { side: "bottom", at: { x: x + w / 2, y: y + h } },
  { side: "left", at: { x, y: y + h / 2 } },
]

export const barAnchor = ({ x, y, w }: Rect): Point => ({ x: x + w / 2, y: y - BAR_GAP })

const inside = ({ x, y, w, h }: Rect, at: Point) => at.x >= x && at.x <= x + w && at.y >= y && at.y <= y + h

export const shapeAt = (rects: ReadonlyMap<string, Rect>, at: Point, except: string): string | null =>
  [...rects].find(([id, rect]) => id !== except && inside(rect, at))?.[0] ?? null

export const newShapeAt = (dropped: Point): Point => ({
  x: Math.round(dropped.x - NODE.w / 2),
  y: Math.round(dropped.y - NODE.h / 2),
})

export const midOf = (path: string): Point | null => {
  const numbers = path.match(/-?\d+(\.\d+)?/g)?.map(Number) ?? []
  if (numbers.length < 4) return null
  const [x1, y1, x2, y2] = [numbers[0], numbers[1], numbers.at(-2), numbers.at(-1)] as [number, number, number, number]
  return { x: (x1 + x2) / 2, y: (y1 + y2) / 2 }
}

export const sameLink = (one: Link | null, other: Link | null) =>
  one !== null && other !== null && one.from === other.from && one.to === other.to

export const SHAPES: readonly NodeShape[] = [
  "rectangle",
  "roundEdges",
  "stadium",
  "subroutine",
  "cylinder",
  "circle",
  "asymmetric",
  "rhombus",
  "hexagon",
  "parallelogram",
  "parallelogramAlt",
  "trapezoid",
  "trapezoidAlt",
  "doubleCircle",
]

export const shapeWords = (shape: NodeShape) => shape.replace(/[A-Z]/g, (letter) => ` ${letter.toLowerCase()}`)

export const arrowBarAnchor = (chip: Rect | undefined, middle: Point): Point =>
  chip ? { x: chip.x + chip.w + ARROW_BAR_GAP, y: chip.y + chip.h / 2 } : { x: middle.x + ARROW_BAR_GAP, y: middle.y }
