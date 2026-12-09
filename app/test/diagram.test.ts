import { readFileSync } from "node:fs"
import { describe, expect, it } from "vitest"
import type { Block } from "../src/generated/mozaic_ui.ts"
import {
  directRoute,
  drawnSize,
  FRAME_PAD,
  framePart,
  NAME_H,
  onCanvas,
  placedDiagram,
  shiftedBy,
} from "../src/renderer/diagram.ts"
import { arrowKey, laidOut, NODE } from "../src/renderer/graph.ts"

const arrow = (from: string, to: string, label?: string) => ({ from, to, label })

const flow = [arrow("lists", "tables", "seed"), arrow("lists", "labels", "names"), arrow("tables", "page")]

const ids = ["lists", "tables", "labels", "page"]

const free = ids.map((id) => ({ id, at: null }))

const box = (x: number, y: number) => ({ x, y, w: NODE.w, h: NODE.h })

const starts = (d: string | undefined) => d?.split(" ").slice(1, 3).map(Number)

const ends = (d: string | undefined) => d?.split(" ").slice(-2).map(Number)

describe("a diagram's layout on the canvas", () => {
  it("is the graph's own layout when no shape was moved", () => {
    const placed = placedDiagram(free, flow)
    const laid = laidOut(ids, flow)
    expect(placed.at).toEqual(laid.at)
    expect(placed.paths).toEqual(laid.paths)
    expect(placed.box.x).toBe(0)
    expect(placed.box.y).toBe(0)
    expect(placed.box.w).toBeGreaterThanOrEqual(laid.width)
  })

  it("puts a moved shape where it was moved and leaves the others where the layout put them", () => {
    const laid = laidOut(ids, flow)
    const placed = placedDiagram(
      free.map((node) => (node.id === "labels" ? { id: "labels", at: { x: 600, y: -80 } } : node)),
      flow,
    )
    expect(placed.at.get("labels")).toEqual({ x: 600, y: -80 })
    expect(placed.at.get("tables")).toEqual(laid.at.get("tables"))
    expect(placed.paths.get(arrowKey(arrow("tables", "page")))).toBe(laid.paths.get(arrowKey(arrow("tables", "page"))))
    expect(placed.paths.get(arrowKey(arrow("lists", "labels")))).not.toBe(
      laid.paths.get(arrowKey(arrow("lists", "labels"))),
    )
    expect(placed.box.y).toBe(-80)
    expect(placed.box.x + placed.box.w).toBe(600 + NODE.w)
  })

  it("keeps an arrow's words on its line and off every shape after a move", () => {
    const placed = placedDiagram(
      free.map((node) => (node.id === "tables" ? { id: "tables", at: { x: 400, y: 300 } } : node)),
      flow,
    )
    const chip = placed.labels.get(arrowKey(arrow("lists", "tables")))
    expect(chip).toBeDefined()
    for (const [, at] of placed.at) {
      const shape = box(at.x, at.y)
      const apart =
        (chip?.x ?? 0) + (chip?.w ?? 0) <= shape.x ||
        shape.x + shape.w <= (chip?.x ?? 0) ||
        (chip?.y ?? 0) + (chip?.h ?? 0) <= shape.y ||
        shape.y + shape.h <= (chip?.y ?? 0)
      expect(apart).toBe(true)
    }
  })
})

describe("an arrow to a moved shape", () => {
  it("leaves the bottom and enters the top when the shape is below", () => {
    const { d } = directRoute(box(0, 0), box(0, 200))
    expect(starts(d)).toEqual([NODE.w / 2, NODE.h])
    expect(ends(d)).toEqual([NODE.w / 2, 200])
  })

  it("leaves the top and enters the bottom when the shape is above", () => {
    const { d } = directRoute(box(0, 200), box(300, 0))
    expect(starts(d)).toEqual([NODE.w / 2, 200])
    expect(ends(d)).toEqual([300 + NODE.w / 2, NODE.h])
  })

  it("runs side to side when the two shapes are level", () => {
    expect(starts(directRoute(box(0, 0), box(400, 10)).d)).toEqual([NODE.w, NODE.h / 2])
    expect(ends(directRoute(box(0, 0), box(400, 10)).d)).toEqual([400, 10 + NODE.h / 2])
    expect(starts(directRoute(box(400, 0), box(0, 10)).d)).toEqual([400, NODE.h / 2])
  })

  it("draws two opposite arrows apart", () => {
    const there = directRoute(box(0, 0), box(0, 200), true)
    const back = directRoute(box(0, 200), box(0, 0), true)
    expect(starts(there.d)?.[0]).not.toBe(ends(back.d)?.[0])
  })
})

describe("a diagram's place on the canvas", () => {
  it("covers its name above and its shapes inside a padded frame", () => {
    const shapes = { x: -40, y: 20, w: 300, h: 200 }
    expect(onCanvas({ x: 100, y: 50 }, shapes)).toEqual({
      x: 60,
      y: 70,
      w: 300 + 2 * FRAME_PAD,
      h: 200 + 2 * FRAME_PAD + NAME_H,
    })
    expect(framePart(shapes)).toEqual({ x: -40, y: 20 + NAME_H, w: 300 + 2 * FRAME_PAD, h: 200 + 2 * FRAME_PAD })
  })

  it("moves a shape by the pointer's travel at the canvas's scale, in whole pixels", () => {
    expect(shiftedBy({ x: 10, y: 20 }, { x: 45, y: -15 }, 0.5)).toEqual({ x: 100, y: -10 })
    expect(shiftedBy({ x: 0, y: 0 }, { x: 1, y: 1 }, 3)).toEqual({ x: 0, y: 0 })
  })

  it("is first placed as big as what it draws", () => {
    const graph: Block = {
      _tag: "graph",
      label: "Flow",
      nodes: ids.map((id) => ({
        id,
        label: id,
        detail: null,
        tone: null,
        action: null,
        shape: null,
        change: null,
        at: null,
      })),
      edges: [],
    }
    const size = drawnSize([graph])
    expect(size.w).toBeGreaterThanOrEqual(ids.length * NODE.w + 2 * FRAME_PAD)
    expect(size.h).toBe(NODE.h + 2 * FRAME_PAD + NAME_H)
    expect(drawnSize([])).toEqual({ w: 2 * FRAME_PAD, h: 2 * FRAME_PAD + NAME_H })
  })
})

describe("the shipped themes", () => {
  const toml = readFileSync(new URL("../../extensions/canvas/mozaic.toml", import.meta.url), "utf8")
  const themes = toml.split(/^\[\[theme\]\]$/m).slice(1)

  it("each lift a diagram's shapes with a small drop shadow", () => {
    expect(themes).toHaveLength(4)
    for (const theme of themes) expect(theme).toMatch(/^shape-shadow = "drop-shadow\([^"]+\)"$/m)
  })
})
