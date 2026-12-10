import { describe, expect, it } from "vitest"
import {
  boxAround,
  clipOf,
  insetOf,
  keepsDrawing,
  keyOf,
  pathOf,
  scaleOf,
  stale,
  streamOf,
  stylesOf,
  visibleParts,
} from "../src/renderer/webPlace.ts"

const box = (left: number, top: number, right: number, bottom: number) => ({ left, top, right, bottom })

describe("which pages are kept", () => {
  it("names a panel's page by its stream and a kit block's by the stream and block", () => {
    expect(keyOf("web-1")).toBe("web-1")
    expect(keyOf("web-1", "web:2")).toBe("web-1#web:2")
    expect(streamOf("web-1#web:2")).toBe("web-1")
    expect(streamOf("web-1")).toBe("web-1")
  })

  it("lets go of the pages whose panel is in no workspace", () => {
    const live = new Set(["a", "b"])
    expect(stale(["a", "b#web:0", "c", "c#web:1"], live)).toEqual(["c", "c#web:1"])
  })

  it("keeps everything while every panel is still there", () => {
    expect(stale(["a"], new Set(["a"]))).toEqual([])
  })
})

describe("where a kept page is drawn", () => {
  it("is the visible part of its place inside every clipping ancestor", () => {
    expect(clipOf(box(0, 0, 100, 100), [box(10, 20, 500, 60), box(0, 0, 50, 500)])).toEqual(box(10, 20, 50, 60))
  })

  it("is nowhere once an ancestor hides all of it", () => {
    expect(clipOf(box(0, 0, 100, 100), [box(200, 200, 300, 300)])).toBeNull()
  })

  it("is all of it with no clipping ancestor", () => {
    expect(clipOf(box(0, 0, 100, 100), [])).toEqual(box(0, 0, 100, 100))
  })

  it("insets the clip in the page's own pixels, undoing the zoom", () => {
    expect(insetOf(box(0, 0, 100, 100), box(10, 0, 100, 50), 0.5)).toBe("inset(0px 0px 100px 20px)")
  })

  it("reads the zoom from how wide it is shown against how wide it is laid out", () => {
    expect(scaleOf(70, 100)).toBe(0.7)
    expect(scaleOf(70, 0)).toBe(1)
  })

  it("sizes the page as laid out and scales it to where it is shown", () => {
    const styles = stylesOf(box(10, 20, 80, 90), { w: 100, h: 100 }, [box(10, 20, 80, 90)])
    expect(styles).toMatchObject({
      left: "10px",
      top: "20px",
      width: "100px",
      height: "100px",
      transform: "scale(0.7)",
    })
  })
})

describe("when pages are drawn", () => {
  it("draws only while some kept page has a place in the window", () => {
    expect(keepsDrawing([])).toBe(false)
    expect(keepsDrawing([null, null])).toBe(false)
    expect(keepsDrawing([null, "slot"])).toBe(true)
  })
})

describe("what is cut from a kept page", () => {
  it("is nothing when nothing is above it", () => {
    expect(visibleParts(box(0, 0, 100, 100), [])).toEqual([box(0, 0, 100, 100)])
  })

  it("keeps the part a panel lying across its edge leaves", () => {
    expect(visibleParts(box(0, 0, 100, 100), [box(60, -20, 200, 120)])).toEqual([box(0, 0, 60, 100)])
  })

  it("cuts around a box inside it in four parts that fill the rest", () => {
    const parts = visibleParts(box(0, 0, 100, 100), [box(40, 40, 60, 60)])
    expect(parts).toHaveLength(4)
    const area = parts.reduce((sum, part) => sum + (part.right - part.left) * (part.bottom - part.top), 0)
    expect(area).toBe(10_000 - 400)
  })

  it("cuts around several boxes", () => {
    const parts = visibleParts(box(0, 0, 100, 100), [box(0, 0, 50, 100), box(50, 0, 100, 50)])
    expect(parts).toEqual([box(50, 50, 100, 100)])
  })

  it("is nowhere once boxes cover all of it", () => {
    expect(visibleParts(box(10, 10, 90, 90), [box(0, 0, 100, 100)])).toEqual([])
  })

  it("ignores boxes that do not touch it", () => {
    expect(visibleParts(box(0, 0, 100, 100), [box(200, 200, 300, 300)])).toEqual([box(0, 0, 100, 100)])
  })

  it("draws the parts as one path in the page's own pixels, undoing the zoom", () => {
    expect(pathOf(box(100, 100, 200, 200), [box(100, 100, 150, 200)], 0.5)).toBe("path('M 0 0 h 100 v 200 h -100 Z')")
  })

  it("insets a single uncut clip and draws a path once something is cut", () => {
    const whole = box(0, 0, 100, 100)
    expect(stylesOf(whole, { w: 100, h: 100 }, [whole]).clipPath).toBe("inset(0px 0px 0px 0px)")
    expect(stylesOf(whole, { w: 100, h: 100 }, [box(0, 0, 60, 100)]).clipPath).toBe("inset(0px 40px 0px 0px)")
    const cut = stylesOf(whole, { w: 100, h: 100 }, [box(0, 0, 40, 100), box(60, 0, 100, 100)])
    expect(cut.clipPath).toBe("path('M 0 0 h 40 v 100 h -40 Z M 60 0 h 40 v 100 h -40 Z')")
  })
})

describe("what a diagram covers", () => {
  it("is the box around all its parts, its name and its shapes", () => {
    expect(boxAround([box(10, 0, 90, 16), box(0, 20, 200, 160), box(40, 30, 120, 80)])).toEqual(box(0, 0, 200, 160))
  })

  it("leaves out parts with no size, and is nothing when nothing has size", () => {
    expect(boxAround([box(5, 5, 5, 40), box(0, 20, 100, 60)])).toEqual(box(0, 20, 100, 60))
    expect(boxAround([box(5, 5, 5, 5)])).toBeNull()
    expect(boxAround([])).toBeNull()
  })
})
