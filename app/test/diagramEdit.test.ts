import { describe, expect, it } from "vitest"
import {
  ARROW_BAR_GAP,
  arrowBarAnchor,
  BAR_GAP,
  barAnchor,
  dotsOf,
  midOf,
  newShapeAt,
  shapeAt,
} from "../src/renderer/diagramEdit.ts"
import { wireShape } from "../src/renderer/diagramRequests.ts"
import { NODE } from "../src/renderer/graph.ts"

const rect = { x: 100, y: 60, w: NODE.w, h: NODE.h }

describe("a selected shape's dots", () => {
  it("sit in the middle of each of its four sides", () => {
    expect(dotsOf(rect)).toEqual([
      { side: "top", at: { x: 168, y: 60 } },
      { side: "right", at: { x: 236, y: 80 } },
      { side: "bottom", at: { x: 168, y: 100 } },
      { side: "left", at: { x: 100, y: 80 } },
    ])
  })
})

describe("a selected shape's bar", () => {
  it("is centred above the shape", () => {
    expect(barAnchor(rect)).toEqual({ x: 168, y: 60 - BAR_GAP })
  })
})

describe("where an arrow was dropped", () => {
  const rects = new Map([
    ["a", rect],
    ["b", { x: 400, y: 60, w: NODE.w, h: NODE.h }],
  ])

  it("ends at the other shape under the pointer", () => {
    expect(shapeAt(rects, { x: 450, y: 70 }, "a")).toBe("b")
  })

  it("ends at nothing over empty space or over its own shape", () => {
    expect(shapeAt(rects, { x: 300, y: 70 }, "a")).toBeNull()
    expect(shapeAt(rects, { x: 150, y: 70 }, "a")).toBeNull()
  })
})

describe("a shape added by dropping an arrow", () => {
  it("is centred on where it was dropped", () => {
    expect(newShapeAt({ x: 300, y: 200 })).toEqual({ x: 300 - NODE.w / 2, y: 200 - NODE.h / 2 })
    expect(newShapeAt({ x: 300.4, y: 200.6 })).toEqual({ x: 232, y: 181 })
  })
})

describe("the middle of an arrow", () => {
  it("is halfway between where its path starts and ends", () => {
    expect(midOf("M 10 20 C 10 30 50 30 50 60")).toEqual({ x: 30, y: 40 })
    expect(midOf("")).toBeNull()
  })
})

describe("an outline named for the diagram extension", () => {
  it("is written the way its requests name it", () => {
    expect(wireShape("rectangle")).toBe("rectangle")
    expect(wireShape("roundEdges")).toBe("round-edges")
    expect(wireShape("parallelogramAlt")).toBe("parallelogram-alt")
  })
})

describe("a selected arrow's bar", () => {
  it("sits to the right of the arrow's words, level with them", () => {
    const chip = { x: 50, y: 100, w: 60, h: 20 }
    expect(arrowBarAnchor(chip, { x: 80, y: 110 })).toEqual({ x: 110 + ARROW_BAR_GAP, y: 110 })
  })

  it("sits to the right of the line's middle when the arrow has no words", () => {
    expect(arrowBarAnchor(undefined, { x: 80, y: 110 })).toEqual({ x: 80 + ARROW_BAR_GAP, y: 110 })
  })
})
