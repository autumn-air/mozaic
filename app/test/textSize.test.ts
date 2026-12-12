import { describe, expect, it } from "vitest"
import { percentOf, resized, scaledSize, scaledStyle } from "../src/renderer/textSize.ts"

describe("a panel's text scale", () => {
  it("steps 10% between 50% and 200% and resets to 100%", () => {
    expect(resized(1, "zoom-in")).toBe(1.1)
    expect(resized(1.1, "zoom-in")).toBe(1.2)
    expect(resized(0.5, "zoom-out")).toBe(0.5)
    expect(resized(2, "zoom-in")).toBe(2)
    expect(resized(1.7, "zoom-reset")).toBe(1)
  })

  it("draws a terminal's output blocks larger or smaller by the same share, and not at all at 100%", () => {
    expect(scaledStyle(1.2)).toEqual({ zoom: 1.2 })
    expect(scaledStyle(0.8)).toEqual({ zoom: 0.8 })
    expect(scaledStyle(1)).toBeUndefined()
  })

  it("scales a font size and names the share", () => {
    expect(scaledSize(13, 1.2)).toBe(16)
    expect(percentOf(1.2)).toBe("120%")
  })
})
