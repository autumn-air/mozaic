import { describe, expect, test } from "vitest"
import {
  decodeWishes,
  found,
  hiddenSizeOf,
  kindOfWanted,
  NARROW_WIDTH,
  newlyWanted,
  newWishes,
  noPanelWith,
  panelsShowing,
  SHOWN_HEIGHT,
  SHOWN_WIDTH,
  tried,
  wishKey,
} from "../src/renderer/sketchPictures.ts"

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

  test("a panel asked for with no width is read with the width left out", () => {
    expect(decodeWishes(JSON.stringify([{ panel: "p1" }, { panel: "p2", width: 280 }]))).toEqual([
      { panel: "p1", width: null },
      { panel: "p2", width: 280 },
    ])
  })

  test("only the paths not already being taken are new", () => {
    expect(newlyWanted(new Set(["/a.sketch.json"]), ["/a.sketch.json", "/b.sketch.json"])).toEqual(["/b.sketch.json"])
    expect(newlyWanted(new Set(), [])).toEqual([])
  })

  test("a sidebar is 280 points wide", () => {
    expect(NARROW_WIDTH).toBe(280)
  })

  test("a picture asked for is told apart by its panel and width", () => {
    expect(wishKey({ panel: "p1", width: null })).not.toBe(wishKey({ panel: "p1", width: 400 }))
    const taking = new Set([wishKey({ panel: "p1", width: null })])
    expect(
      newWishes(taking, [
        { panel: "p1", width: null },
        { panel: "p1", width: 400 },
      ]),
    ).toEqual([{ panel: "p1", width: 400 }])
  })

  test("a sidebar app is drawn as an app and any other panel as its own kind", () => {
    const kinds = new Map([["p1", "mozaic:terminal"]])
    expect(kindOfWanted("app:mozaic:extensions", kinds)).toBe("mozaic:app")
    expect(kindOfWanted("p1", kinds)).toBe("mozaic:terminal")
    expect(kindOfWanted("gone", kinds)).toBeUndefined()
  })

  test("a picture is as wide as asked, else as the open panel, else a standard size", () => {
    const shown = { width: 700, height: 500 }
    expect(hiddenSizeOf({ panel: "p1", width: 300 }, shown)).toEqual({ width: 300, height: 500 })
    expect(hiddenSizeOf({ panel: "p1", width: null }, shown)).toEqual(shown)
    expect(hiddenSizeOf({ panel: "app:x", width: null }, null)).toEqual({ width: SHOWN_WIDTH, height: SHOWN_HEIGHT })
  })

  test("a panel that opens a moment late is waited for, and one that never opens is given up on", async () => {
    let looks = 0
    expect(await found(() => (++looks > 2 ? "p1" : undefined), 50, 1)).toBe("p1")
    expect(await found(() => undefined, 5, 1)).toBeUndefined()
  })

  test("a picture that fails once is taken again, and one that fails twice says why", async () => {
    let tries = 0
    const late = async () => {
      if (++tries === 1) throw new Error("The window gave back an empty picture")
      return "/a.png"
    }
    expect(await tried(late)).toEqual({ path: "/a.png", why: null })
    const never = () => Promise.reject(new Error("The window gave back an empty picture"))
    expect(await tried(never)).toEqual({ path: null, why: "The window gave back an empty picture" })
  })

  test("a panel nobody has open is named, with where to find the open ones", () => {
    expect(noPanelWith("panel:gone")).toContain("panel:gone")
    expect(noPanelWith("panel:gone")).toContain("workspace_list_panels")
  })
})
