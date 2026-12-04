import { describe, expect, it } from "vitest"
import { anchoredBelow, fittedAt, nudgedInside, placedAside } from "../src/renderer/fitted.ts"

const edges = { right: 800, bottom: 600 }

describe("a menu's place", () => {
  it("opens below its button, or above when there's no room, and stays inside the window", () => {
    const size = { width: 200, height: 100 }
    expect(anchoredBelow({ left: 10, top: 20, bottom: 40 }, size, edges)).toEqual({ x: 10, y: 44 })
    expect(anchoredBelow({ left: 700, top: 550, bottom: 570 }, size, edges)).toEqual({ x: 600, y: 446 })
  })

  it("opens at the point asked, flipped up or pulled in where it would spill", () => {
    const size = { width: 200, height: 100 }
    expect(fittedAt({ x: 50, y: 60 }, size, edges)).toEqual({ x: 50, y: 60 })
    expect(fittedAt({ x: 750, y: 560 }, size, edges)).toEqual({ x: 600, y: 460 })
  })

  it("opens a submenu 4px clear of its menu, on the left when the right has no room", () => {
    const size = { width: 200, height: 100 }
    expect(placedAside({ left: 100, right: 300, top: 50 }, size, edges)).toEqual({ x: 304, y: 45 })
    expect(placedAside({ left: 500, right: 700, top: 50 }, size, edges)).toEqual({ x: 296, y: 45 })
    expect(placedAside({ left: 100, right: 300, top: 560 }, size, edges)).toEqual({ x: 304, y: 500 })
  })

  it("pulls a menu placed in its own box back inside the window", () => {
    expect(nudgedInside({ left: 50, top: 60, right: 250, bottom: 160 }, edges)).toEqual({ x: 0, y: 0 })
    expect(nudgedInside({ left: 700, top: 550, right: 900, bottom: 650 }, edges)).toEqual({ x: -100, y: -50 })
    expect(nudgedInside({ left: -20, top: -10, right: 180, bottom: 90 }, edges)).toEqual({ x: 24, y: 14 })
  })
})
