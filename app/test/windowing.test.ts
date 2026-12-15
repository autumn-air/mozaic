import { describe, expect, it } from "vitest"
import { grown, hiddenRows, lastRows, moreLabel, shownRows, startsAt } from "../src/renderer/windowing.ts"

describe("a long list shows a page at a time", () => {
  it("starts with one page, or all of a short list", () => {
    expect(startsAt(5000)).toBe(100)
    expect(startsAt(30)).toBe(30)
    expect(startsAt(0)).toBe(0)
  })

  it("grows by a page and stops at the end", () => {
    expect(grown(100, 5000)).toBe(200)
    expect(grown(4950, 5000)).toBe(5000)
    expect(grown(5000, 5000)).toBe(5000)
  })

  it("counts what stays hidden, never below none", () => {
    expect(shownRows(200, 150)).toBe(150)
    expect(hiddenRows(100, 5000)).toBe(4900)
    expect(hiddenRows(200, 150)).toBe(0)
  })

  it("says how many more a button would show", () => {
    expect(moreLabel(4900)).toBe("Show 100 more of 4900")
    expect(moreLabel(40)).toBe("Show 40 more of 40")
  })

  it("keeps the newest rows when a list grows at its end", () => {
    expect(lastRows([1, 2, 3, 4, 5], 2)).toEqual([4, 5])
    expect(lastRows([1, 2], 5)).toEqual([1, 2])
  })
})
