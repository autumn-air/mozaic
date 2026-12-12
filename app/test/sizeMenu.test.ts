import { describe, expect, it } from "vitest"
import { fitsContent, quickRect, sizeChoice, textChoice } from "../src/renderer/sizeMenu.ts"

const RECT = { x: 40, y: 60, w: 720, h: 460 }

const VIEW = { w: 1400, h: 900 }

describe("a panel's quick sizes", () => {
  it("make it narrow or wide and keep its top-left corner and height", () => {
    expect(quickRect(RECT, "narrow", VIEW)).toEqual({ x: 40, y: 60, w: 480, h: 460 })
    expect(quickRect(RECT, "wide", VIEW)).toEqual({ x: 40, y: 60, w: 1080, h: 460 })
  })

  it("make it as tall as the view and keep its top-left corner and width", () => {
    expect(quickRect(RECT, "tall", VIEW)).toEqual({ x: 40, y: 60, w: 720, h: 900 })
  })

  it("fit it to what it shows, up to the most a panel takes", () => {
    expect(quickRect(RECT, "fit", VIEW, { w: 500, h: 300 })).toEqual({ x: 40, y: 60, w: 500, h: 300 })
    expect(quickRect(RECT, "fit", VIEW, { w: 9000, h: 9000 })).toEqual({ x: 40, y: 60, w: 2400, h: 1600 })
  })

  it("leave it as it is when what it shows can't be measured", () => {
    expect(quickRect(RECT, "fit", VIEW)).toEqual(RECT)
  })
})

describe("the Size menu", () => {
  const labels = (kind: string) => {
    const choice = sizeChoice(
      kind,
      RECT,
      () => undefined,
      () => undefined,
    )
    return "choices" in choice ? choice.choices.map(({ label }) => label) : []
  }

  it("offers Fit to content only for what can be measured, and names the kind it fills in", () => {
    expect(labels("mozaic:file")).toEqual(["Narrow", "Wide", "Tall", "Fit to content", "Use this size for new files"])
    expect(labels("mozaic:web")).toEqual(["Narrow", "Wide", "Tall", "Use this size for new web pages"])
    expect(labels("mozaic:git")).toEqual(["Narrow", "Wide", "Tall", "Use this size for new apps"])
    expect(fitsContent("mozaic:terminal")).toBe(true)
    expect(fitsContent("mozaic:web")).toBe(false)
  })

  it("says the size it would keep", () => {
    const choice = sizeChoice(
      "mozaic:file",
      RECT,
      () => undefined,
      () => undefined,
    )
    const last = "choices" in choice ? choice.choices.at(-1) : undefined
    expect(last?.description).toBe("720 × 460")
  })
})

describe("the Text size menu", () => {
  const noop = () => undefined

  it("offers the panel's text size for every panel of its kind", () => {
    const choice = textChoice("mozaic:file", 1.2, 1, noop)
    expect(choice?.choices.map(({ label }) => label)).toEqual(["Use 120% for every file"])
    expect(textChoice("mozaic:web", 1.3, 1, noop)?.choices[0]?.label).toBe("Use 130% for every web page")
  })

  it("counts the kind's own share in the size it offers", () => {
    expect(textChoice("mozaic:terminal", 1.1, 1.1, noop)?.choices[0]?.label).toBe("Use 121% for every terminal")
  })

  it("offers nothing when the size is the kind's already or out of what a kind takes", () => {
    expect(textChoice("mozaic:file", 1, 1, noop)).toBeUndefined()
    expect(textChoice("mozaic:file", 1.7, 1, noop)).toBeUndefined()
    expect(textChoice("mozaic:file", 0.6, 1, noop)).toBeUndefined()
  })
})
