import { describe, expect, test } from "vitest"
import { NARROW_WIDTH, newlyWanted, panelsShowing } from "../src/renderer/sketchPictures.ts"

describe("sketch pictures", () => {
  const keys = new Map([
    ["p1", "/a.sketch.json"],
    ["p2", "/a.sketch.json"],
    ["p3", "/b.sketch.json"],
    ["t1", "/a.sketch.json"],
  ])
  const kinds = new Map([
    ["p1", "mozaic:sketch"],
    ["p2", "mozaic:sketch"],
    ["p3", "mozaic:sketch"],
    ["t1", "mozaic:terminal"],
  ])

  test("the panels showing a sketch are its sketch panels", () => {
    expect(panelsShowing("/a.sketch.json", keys, kinds)).toEqual(["p1", "p2"])
    expect(panelsShowing("/none.sketch.json", keys, kinds)).toEqual([])
  })

  test("only the paths not already being taken are new", () => {
    expect(newlyWanted(new Set(["/a.sketch.json"]), ["/a.sketch.json", "/b.sketch.json"])).toEqual(["/b.sketch.json"])
    expect(newlyWanted(new Set(), [])).toEqual([])
  })

  test("a sidebar is 280 points wide", () => {
    expect(NARROW_WIDTH).toBe(280)
  })
})
