import { describe, expect, it } from "vitest"
import { findQuery, located, matchesIn, stepped } from "../src/renderer/find.ts"

describe("find", () => {
  it("finds every match, ignoring case unless asked", () => {
    expect(matchesIn("Plan the plan, PLAN", "plan", false)).toEqual([
      { from: 0, to: 4 },
      { from: 9, to: 13 },
      { from: 15, to: 19 },
    ])
    expect(matchesIn("Plan the plan, PLAN", "plan", true)).toEqual([{ from: 9, to: 13 }])
    expect(matchesIn("aaaa", "aa", false)).toEqual([
      { from: 0, to: 2 },
      { from: 2, to: 4 },
    ])
    expect(matchesIn("anything", "", false)).toEqual([])
  })

  it("steps through matches and wraps around", () => {
    expect(stepped(null, 3, 1)).toBe(0)
    expect(stepped(null, 3, -1)).toBe(2)
    expect(stepped(2, 3, 1)).toBe(0)
    expect(stepped(0, 3, -1)).toBe(2)
    expect(stepped(1, 0, 1)).toBeNull()
  })

  it("finds which piece of text an offset falls in", () => {
    const starts = [0, 5, 5, 12]
    expect(located(starts, 0)).toBe(0)
    expect(located(starts, 4)).toBe(0)
    expect(located(starts, 5)).toBe(2)
    expect(located(starts, 30)).toBe(3)
  })

  it("starts from the selection unless it spans lines", () => {
    expect(findQuery("render")).toBe("render")
    expect(findQuery("one\ntwo")).toBe("")
  })
})
