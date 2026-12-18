import { describe, expect, it } from "vitest"
import { keptIn, peekFrame, peekShownIn, peekTitle } from "../src/renderer/peek.ts"

const screen = { left: 0, top: 0, width: 1400, height: 900 }
const canvas = { left: 260, top: 48, width: 1000, height: 800 }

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

describe("where a peek floats beside a sidebar", () => {
  it("stays inside the canvas, not over the sidebar, rail or top bar", () => {
    const frame = peekFrame({ left: 100, top: 10, width: 600, height: 400 }, canvas)
    expect(frame.left).toBeGreaterThanOrEqual(canvas.left + 14)
    expect(frame.top).toBeGreaterThanOrEqual(canvas.top + 14)
    expect(frame.left + frame.width).toBeLessThanOrEqual(canvas.left + canvas.width)
    expect(frame.top + frame.height).toBeLessThanOrEqual(canvas.top + canvas.height)
  })

  it("keeps the inset over a panel that sits inside the canvas", () => {
    expect(peekFrame({ left: 300, top: 100, width: 600, height: 400 }, canvas)).toEqual({
      left: 328,
      top: 128,
      width: 544,
      height: 344,
    })
  })

  it("is centered in the canvas when its panel is out of view", () => {
    expect(peekFrame({ left: -900, top: 100, width: 600, height: 400 }, canvas)).toEqual({
      left: 260 + 180,
      top: 48 + 190,
      width: 640,
      height: 420,
    })
  })
})

describe("a peek's title", () => {
  it("names the file and the line", () => {
    expect(peekTitle("/repo/src/token.ts", 12, "File")).toBe("token.ts · line 12")
    expect(peekTitle("/repo/src/token.ts", null, "File")).toBe("token.ts")
    expect(peekTitle(null, null, "References")).toBe("References")
  })
})

describe("where a peek shows", () => {
  it("only in the workspace it was opened from, and any sheet without a peek everywhere", () => {
    expect(peekShownIn({ workspace: "a" }, "a")).toBe(true)
    expect(peekShownIn({ workspace: "a" }, "b")).toBe(false)
    expect(peekShownIn({ workspace: "a" }, null)).toBe(false)
    expect(peekShownIn(undefined, "b")).toBe(true)
  })
})

describe("where a box that starts a thread may sit", () => {
  const box = { width: 420, height: 160 }

  it("stays where it was put when it fits", () => {
    expect(keptIn({ left: 400, top: 200 }, box, canvas)).toEqual({ left: 400, top: 200 })
  })

  it("is pulled in from the right edge of the canvas, keeping an inset", () => {
    const at = keptIn({ left: 1100, top: 200 }, box, canvas)
    expect(at.left + box.width).toBeLessThanOrEqual(canvas.left + canvas.width - 14)
  })

  it("stays clear of the sidebar, the rail and the top bar", () => {
    const at = keptIn({ left: 10, top: 5 }, box, canvas)
    expect(at.left).toBeGreaterThanOrEqual(canvas.left + 14)
    expect(at.top).toBeGreaterThanOrEqual(canvas.top + 14)
  })

  it("is pulled up from the bottom edge", () => {
    const at = keptIn({ left: 400, top: 840 }, box, canvas)
    expect(at.top + box.height).toBeLessThanOrEqual(canvas.top + canvas.height - 14)
  })
})
