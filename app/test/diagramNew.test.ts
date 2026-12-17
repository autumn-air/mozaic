import { describe, expect, it } from "vitest"
import { FRAME_PAD, NAME_H } from "../src/renderer/diagram.ts"
import {
  canvasShape,
  diagramOriginFor,
  freeBelow,
  graphPointIn,
  nearestDiagram,
  panelShape,
  shapeOnDiagram,
} from "../src/renderer/diagramNew.ts"
import { NODE } from "../src/renderer/graph.ts"

const view = { x: 0, y: 0, w: 1000, h: 800 }

const frame = (x: number, y: number) => ({ x, y, w: 200, h: 100 })

describe("the diagram a new shape from empty canvas goes to", () => {
  it("is none when the workspace has no diagram", () => {
    expect(nearestDiagram(new Map(), view, { x: 10, y: 10 })).toBeUndefined()
  })

  it("is the only diagram in view, however far", () => {
    expect(nearestDiagram(new Map([["a", frame(700, 600)]]), view, { x: 10, y: 10 })).toBe("a")
  })

  it("is the one nearest the click by distance to its bounds, and the one clicked inside first", () => {
    const frames = new Map([
      ["far", frame(600, 500)],
      ["near", frame(300, 100)],
      ["wide", { x: 0, y: 400, w: 900, h: 300 }],
    ])
    expect(nearestDiagram(frames, view, { x: 280, y: 150 })).toBe("near")
    expect(nearestDiagram(frames, view, { x: 450, y: 500 })).toBe("wide")
  })

  it("skips a diagram that is off screen", () => {
    const frames = new Map([
      ["off", frame(-400, 10)],
      ["on", frame(800, 600)],
    ])
    expect(nearestDiagram(frames, view, { x: 5, y: 10 })).toBe("on")
    expect(nearestDiagram(new Map([["off", frame(-400, 10)]]), view, { x: 5, y: 10 })).toBeUndefined()
  })
})

describe("what the canvas menu's New shape does", () => {
  it("adds to the nearest diagram, or starts a new one where you clicked when there is none", () => {
    const click = { x: 50, y: 60 }
    expect(canvasShape(new Map([["a", frame(100, 100)]]), view, click)).toEqual({
      kind: "on",
      panel: "a",
      world: click,
    })
    expect(canvasShape(new Map(), view, click)).toEqual({ kind: "diagram", world: click })
  })
})

describe("what a diagram's own menu's New shape does", () => {
  const click = { x: 5, y: 6 }

  it("adds below the shape clicked, joined to it", () => {
    expect(panelShape("a", { node: "gateway" }, click)).toEqual({ kind: "below", panel: "a", from: "gateway" })
  })

  it("adds where you clicked on the name or an arrow", () => {
    expect(panelShape("a", undefined, click)).toEqual({ kind: "on", panel: "a", world: click })
    expect(panelShape("a", { from: "x", to: "y" }, click)).toEqual({ kind: "on", panel: "a", world: click })
  })
})

describe("where a new shape lands", () => {
  it("is centred on the click, in the diagram's own pixels", () => {
    const origin = { x: 100, y: 200 }
    const click = { x: 100 + FRAME_PAD + 300, y: 200 + NAME_H + FRAME_PAD + 90 }
    expect(graphPointIn(origin, click)).toEqual({ x: 300, y: 90 })
    expect(shapeOnDiagram(origin, click)).toEqual({ x: 300 - NODE.w / 2, y: 90 - NODE.h / 2 })
  })

  it("puts a new diagram where its first shape is centred on the click", () => {
    const click = { x: 500, y: 400 }
    const origin = diagramOriginFor(click)
    expect(shapeOnDiagram(origin, click)).toEqual({ x: 0, y: 0 })
  })

  it("is the next free spot below the shape it joins", () => {
    const from = { x: 20, y: 0, w: NODE.w, h: NODE.h }
    const rects = new Map([["from", from]])
    const first = freeBelow(rects, from)
    expect(first.x).toBe(20)
    expect(first.y).toBeGreaterThan(NODE.h)
    const taken = new Map([...rects, ["next", { x: 20, y: first.y, w: NODE.w, h: NODE.h }]])
    expect(freeBelow(taken, from).y).toBeGreaterThan(first.y + NODE.h)
  })
})
