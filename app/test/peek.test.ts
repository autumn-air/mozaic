import { describe, expect, it } from "vitest"
import { peekFrame, peekTitle } from "../src/renderer/peek.ts"

const screen = { width: 1400, height: 900 }

describe("where a peek floats", () => {
  it("covers the panel it was opened from, inset so the panel's edge shows", () => {
    expect(peekFrame({ left: 100, top: 50, width: 600, height: 400 }, screen)).toEqual({
      left: 128,
      top: 78,
      width: 544,
      height: 344,
    })
  })

  it("is centered when there is no panel under it", () => {
    expect(peekFrame(null, screen)).toEqual({ left: 380, top: 240, width: 640, height: 420 })
  })

  it("never grows smaller than a card you can read, nor leaves the window", () => {
    const frame = peekFrame({ left: 1300, top: 800, width: 200, height: 150 }, screen)
    expect(frame.width).toBe(420)
    expect(frame.height).toBe(280)
    expect(frame.left + frame.width).toBeLessThanOrEqual(screen.width)
    expect(frame.top + frame.height).toBeLessThanOrEqual(screen.height)
  })
})

describe("a peek's title", () => {
  it("names the file and the line", () => {
    expect(peekTitle("/repo/src/token.ts", 12, "File")).toBe("token.ts · line 12")
    expect(peekTitle("/repo/src/token.ts", null, "File")).toBe("token.ts")
    expect(peekTitle(null, null, "References")).toBe("References")
  })
})
