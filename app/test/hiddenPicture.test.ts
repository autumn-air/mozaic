import { describe, expect, test } from "vitest"
import { hiddenQuery, hiddenSize, isHidden, oneX } from "../src/main/pictures.ts"

describe("the hidden window for a narrow picture", () => {
  const hidden = { panel: "panel:7", kind: "mozaic:sketch", width: 280, height: 410.4 }

  test("only a panel, a kind, and a size ask for one", () => {
    expect(isHidden(hidden)).toBe(true)
    expect(isHidden({ ...hidden, panel: 7 })).toBe(false)
    expect(isHidden({ ...hidden, width: Number.NaN })).toBe(false)
    expect(isHidden(null)).toBe(false)
  })

  test("it loads the page naming the panel and its kind", () => {
    expect(hiddenQuery(hidden, "/home/a")).toEqual({ home: "/home/a", picture: "panel:7", kind: "mozaic:sketch" })
  })

  test("it is the panel's width and height in the zoom the page is drawn at", () => {
    expect(hiddenSize(hidden, 1)).toEqual({ width: 280, height: 410 })
    expect(hiddenSize(hidden, 1.5)).toEqual({ width: 420, height: 616 })
  })
})

describe("a picture Mozaic takes itself", () => {
  test("is saved at the size it was shown, not at a Retina screen's pixels", () => {
    expect(oneX({ width: 560, height: 820 }, { width: 280, height: 410 })).toEqual({ width: 280, height: 410 })
  })

  test("is left alone when it is already that size", () => {
    expect(oneX({ width: 280, height: 410 }, { width: 280, height: 410 })).toBeNull()
  })
})
