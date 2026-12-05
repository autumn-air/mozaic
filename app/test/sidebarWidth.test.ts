import { describe, expect, it } from "vitest"
import {
  clampedWidth,
  draggedWidth,
  SIDEBAR_MAX,
  SIDEBAR_MIN,
  sidebarStyle,
  withWidth,
} from "../src/renderer/sidebarWidth.ts"

describe("sidebar widths", () => {
  it("keep a dragged width between the least and most a sidebar can be", () => {
    expect(clampedWidth(100, 2000)).toBe(SIDEBAR_MIN)
    expect(clampedWidth(5000, 4000)).toBe(SIDEBAR_MAX)
    expect(clampedWidth(412.6, 2000)).toBe(413)
  })

  it("never take more than half the window", () => {
    expect(clampedWidth(600, 1000)).toBe(500)
  })

  it("grow the right sidebar as the pointer moves left, and the left one as it moves right", () => {
    expect(draggedWidth("right", 280, 1000, 900)).toBe(380)
    expect(draggedWidth("left", 280, 300, 400)).toBe(380)
  })

  it("change one side's width and leave the other's", () => {
    expect(withWidth({ left: 300 }, "right", 420)).toEqual({ left: 300, right: 420 })
    expect(withWidth({ left: 300, right: 420 }, "right", undefined)).toEqual({ left: 300 })
  })

  it("set only the widths someone chose", () => {
    expect(sidebarStyle({})).toEqual({})
    expect(sidebarStyle({ right: 420 })).toEqual({ "--right": "420px" })
    expect(sidebarStyle({ left: 300, right: 420 })).toEqual({ "--left": "300px", "--right": "420px" })
  })
})
