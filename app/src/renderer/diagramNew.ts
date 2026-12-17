import type { Point, Rect } from "./canvas.ts"
import { FRAME_PAD, NAME_H } from "./diagram.ts"
import { newShapeAt } from "./diagramEdit.ts"
import type { DiagramElement } from "./diagramElement.ts"
import { NODE } from "./graph.ts"

export const NEW_SHAPE = "New shape"

export const NEW_DIAGRAM_NAME = "Diagram"

export const NEW_DIAGRAM = { diagram: NEW_DIAGRAM_NAME, label: NEW_DIAGRAM_NAME, nodes: [], edges: [] }

const BELOW_GAP = 40

export type NewShapeAt =
  | { readonly kind: "on"; readonly panel: string; readonly world: Point }
  | { readonly kind: "below"; readonly panel: string; readonly from: string }
  | { readonly kind: "diagram"; readonly world: Point }

const apart = (low: number, size: number, point: number) => Math.max(low - point, 0, point - low - size)

export const distanceTo = (rect: Rect, at: Point) =>
  Math.hypot(apart(rect.x, rect.w, at.x), apart(rect.y, rect.h, at.y))

const meets = (one: Rect, other: Rect) =>
  one.x < other.x + other.w && other.x < one.x + one.w && one.y < other.y + other.h && other.y < one.y + one.h

export const nearestDiagram = (frames: ReadonlyMap<string, Rect>, view: Rect, at: Point): string | undefined =>
  [...frames]
    .filter(([, frame]) => meets(frame, view))
    .map(([panel, frame]) => [panel, distanceTo(frame, at)] as const)
    .reduce<readonly [string, number] | undefined>(
      (best, each) => (best && best[1] <= each[1] ? best : each),
      undefined,
    )?.[0]

export const canvasShape = (frames: ReadonlyMap<string, Rect>, view: Rect, world: Point): NewShapeAt => {
  const panel = nearestDiagram(frames, view, world)
  return panel === undefined ? { kind: "diagram", world } : { kind: "on", panel, world }
}

export const panelShape = (panel: string, element: DiagramElement | undefined, world: Point): NewShapeAt =>
  element && "node" in element ? { kind: "below", panel, from: element.node } : { kind: "on", panel, world }

export const graphPointIn = (origin: Point, world: Point): Point => ({
  x: world.x - origin.x - FRAME_PAD,
  y: world.y - origin.y - NAME_H - FRAME_PAD,
})

export const shapeOnDiagram = (origin: Point, world: Point): Point => newShapeAt(graphPointIn(origin, world))

export const diagramOriginFor = (world: Point): Point => ({
  x: Math.round(world.x - FRAME_PAD - NODE.w / 2),
  y: Math.round(world.y - NAME_H - FRAME_PAD - NODE.h / 2),
})

export const freeBelow = (rects: ReadonlyMap<string, Rect>, from: Rect): Point => {
  const others = [...rects.values()]
  const step = NODE.h + BELOW_GAP
  const taken = (y: number) => others.some((other) => meets({ x: from.x, y, w: from.w, h: NODE.h }, other))
  const free = Array.from({ length: others.length + 1 }, (_, row) => from.y + (row + 1) * step).find((y) => !taken(y))
  return { x: Math.round(from.x), y: Math.round(free ?? from.y + step) }
}

export const shapeRectsIn = (section: Element | null, zoom: number): ReadonlyMap<string, Rect> => {
  const box = section?.querySelector<HTMLElement>("figure.graph")?.getBoundingClientRect()
  if (!section || !box) return new Map()
  return new Map(
    [...section.querySelectorAll<HTMLElement>("[data-node]")].flatMap((shape) => {
      const id = shape.dataset.node
      const found = shape.getBoundingClientRect()
      return id === undefined
        ? []
        : [
            [
              id,
              {
                x: (found.left - box.left) / zoom,
                y: (found.top - box.top) / zoom,
                w: found.width / zoom,
                h: found.height / zoom,
              },
            ] as const,
          ]
    }),
  )
}
