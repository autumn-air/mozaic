import { describe, expect, it } from "vitest"
import { beforeOf, liftedBy, placedBefore, scaleOf } from "../src/renderer/sortable.ts"

describe("dragging to reorder", () => {
  const spots = [
    { key: "a", middle: 10 },
    { key: "b", middle: 30 },
    { key: "c", middle: 50 },
  ]

  it("lands before the first item whose middle is below the pointer, or at the end", () => {
    expect(beforeOf(spots, 0)).toBe("a")
    expect(beforeOf(spots, 25)).toBe("b")
    expect(beforeOf(spots, 60)).toBeNull()
  })

  it("moves the item before another, or to the end", () => {
    expect(placedBefore(["a", "b", "c"], "c", "a")).toEqual(["c", "a", "b"])
    expect(placedBefore(["a", "b", "c"], "a", null)).toEqual(["b", "c", "a"])
    expect(placedBefore(["a", "b"], "a", "b")).toEqual(["a", "b"])
    expect(placedBefore(["a", "b"], "new", "gone")).toEqual(["a", "b", "new"])
  })
})

describe("a lifted item under the canvas zoom", () => {
  it("reads the scale from what is shown against what is laid out", () => {
    expect(scaleOf(140, 200)).toBeCloseTo(0.7)
    expect(scaleOf(200, 200)).toBe(1)
    expect(scaleOf(0, 0)).toBe(1)
  })

  it("moves in laid-out pixels so it covers the pointer's travel on screen", () => {
    for (const zoom of [1, 0.7, 0.5, 2])
      for (const [dx, dy] of [
        [0, 0],
        [30, -45],
        [-120, 200],
      ] as const) {
        const by = liftedBy(dx, dy, zoom)
        expect(by.x * zoom).toBeCloseTo(dx)
        expect(by.y * zoom).toBeCloseTo(dy)
      }
  })
})
