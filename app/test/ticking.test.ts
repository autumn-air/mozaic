import { describe, expect, it } from "vitest"
import { allState, allToggled, NOTHING_TICKED, tickedInOrder, toggledRow } from "../src/renderer/ticking.ts"

const rows = ["a", "b", "c", "d"]

describe("ticking rows", () => {
  it("ticks and unticks one", () => {
    const one = toggledRow(NOTHING_TICKED, rows, "b", false)
    expect(tickedInOrder(one, rows)).toEqual(["b"])
    expect(tickedInOrder(toggledRow(one, rows, "b", false), rows)).toEqual([])
  })

  it("ticks a range from the last one, in the rows' order, either way", () => {
    const from = toggledRow(NOTHING_TICKED, rows, "c", false)
    expect(tickedInOrder(toggledRow(from, rows, "a", true), rows)).toEqual(["a", "b", "c"])
    expect(tickedInOrder(toggledRow(from, rows, "d", true), rows)).toEqual(["c", "d"])
  })

  it("leaves hidden rows out of what is ticked and ticks all or none", () => {
    const all = allToggled(NOTHING_TICKED, rows)
    expect(tickedInOrder(all, ["a", "c"])).toEqual(["a", "c"])
    expect(allState(all, rows)).toBe("all")
    expect(allState(toggledRow(all, rows, "a", false), rows)).toBe("some")
    expect(allToggled(all, rows)).toBe(NOTHING_TICKED)
    expect(allState(NOTHING_TICKED, rows)).toBe("none")
  })
})
