import { describe, expect, it } from "vitest"
import { beforeOf, placedBefore } from "../src/renderer/sortable.ts"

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
