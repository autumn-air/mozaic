import { describe, expect, it } from "vitest"
import type { Rect } from "../src/renderer/canvas.ts"
import { SNAP_DISTANCE, snapRect } from "../src/renderer/snapping.ts"

const box = (x: number, y: number, w: number, h: number): Rect => ({ x, y, w, h })
const neighbor = box(400, 100, 300, 200)

describe("snapping a panel", () => {
  it("moves a panel's edge onto a neighbor's within 8 points and draws the guide", () => {
    const was = box(0, 100, 300, 200)
    const { rect, guides } = snapRect(box(94, 103, 300, 200), was, [neighbor], 1)
    expect(rect).toEqual(box(100, 100, 300, 200))
    expect(guides).toContainEqual({ axis: "y", at: 100, from: 100, to: 700 })
  })

  it("snaps a left edge to a neighbor's right edge", () => {
    const { rect } = snapRect(box(704, 50, 300, 200), box(900, 50, 300, 200), [neighbor], 1)
    expect(rect.x).toBe(700)
  })

  it("leaves a panel alone beyond the distance", () => {
    const moving = box(400 - SNAP_DISTANCE - 20, 400, 300, 200)
    const { rect, guides } = snapRect(moving, box(0, 400, 300, 200), [neighbor], 1)
    expect(rect).toEqual(moving)
    expect(guides).toEqual([])
  })

  it("scales the distance by zoom so it is 8 screen points", () => {
    const moving = box(330, 500, 320, 200)
    const was = box(0, 500, 320, 200)
    expect(snapRect(moving, was, [neighbor], 1).rect).toEqual(moving)
    expect(snapRect(moving, was, [neighbor], 0.1).rect.x + 320).toBe(700)
  })

  it("moves a dragged right edge onto a neighbor's and keeps the left edge", () => {
    const { rect } = snapRect(box(0, 0, 395, 200), box(0, 0, 300, 200), [neighbor], 1)
    expect(rect).toEqual(box(0, 0, 400, 200))
  })

  it("matches a neighbor's width while resizing", () => {
    const { rect } = snapRect(box(0, 500, 305, 200), box(0, 500, 200, 200), [neighbor], 1)
    expect(rect.w).toBe(300)
  })

  it("matches a neighbor's height while resizing a bottom edge, without moving sideways", () => {
    const { rect } = snapRect(box(10, 500, 300, 196), box(10, 500, 300, 120), [neighbor], 1)
    expect(rect).toEqual(box(10, 500, 300, 200))
  })

  it("leaves an unchanged axis alone", () => {
    const { rect } = snapRect(box(403, 500, 300, 150), box(403, 500, 300, 100), [neighbor], 1)
    expect(rect.x).toBe(403)
  })
})
