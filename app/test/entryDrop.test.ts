import { describe, expect, it } from "vitest"
import { PANEL_SIZE } from "../src/renderer/canvas.ts"
import { droppedRect, groupAt, offeredForEntry, panelShowing, worldAt } from "../src/renderer/entryDrop.ts"

const kind = (name: string, pick: string | null) => ({ kind: name, panel: { ask: pick === null ? null : { pick } } })
const offered = [kind("mozaic:terminal", null), kind("mozaic:file", "file"), kind("mozaic:file/folder", "folder")]

describe("what a dropped entry opens", () => {
  it("opens a folder in the panel kind that picks folders and a file in the one that picks files", () => {
    expect(offeredForEntry(offered, { path: "/a", name: "a", folder: true })?.kind).toBe("mozaic:file/folder")
    expect(offeredForEntry(offered, { path: "/a/b.md", name: "b.md", folder: false })?.kind).toBe("mozaic:file")
  })

  it("opens nothing when no installed extension picks that kind", () => {
    expect(offeredForEntry([kind("mozaic:terminal", null)], { path: "/a", name: "a", folder: true })).toBeUndefined()
  })

  it("brings forward the panel of that kind already showing the path", () => {
    const panels = [
      { panel: "file:1", kind: "mozaic:file" },
      { panel: "file:2", kind: "mozaic:file/folder" },
    ]
    const keys = new Map([
      ["file:1", "/a"],
      ["file:2", "/a"],
    ])
    expect(panelShowing(panels, keys, "mozaic:file/folder", "/a")).toBe("file:2")
    expect(panelShowing(panels, keys, "mozaic:file/folder", "/b")).toBeUndefined()
  })
})

describe("where a dropped panel lands", () => {
  const camera = { x: 100, y: 50, zoom: 2 }

  it("turns the pointer into canvas coordinates through the canvas's own corner and camera", () => {
    expect(worldAt(camera, { left: 20, top: 10 }, { x: 320, y: 260 })).toEqual({ x: 100, y: 100 })
  })

  it("centers the panel on the pointer when nothing is there", () => {
    const rect = droppedRect({ x: 1000, y: 800 }, PANEL_SIZE, [])
    expect(rect).toEqual({ ...PANEL_SIZE, x: 1000 - PANEL_SIZE.w / 2, y: 800 - PANEL_SIZE.h / 2 })
  })

  it("moves to the nearest free spot when dropped on another panel", () => {
    const taken = { x: 0, y: 0, ...PANEL_SIZE }
    const rect = droppedRect({ x: 300, y: 200 }, PANEL_SIZE, [taken])
    const overlaps = rect.x < taken.w && rect.x + rect.w > 0 && rect.y < taken.h && rect.y + rect.h > 0
    expect(overlaps).toBe(false)
  })
})

describe("which group a drop joins", () => {
  const rects = new Map([
    ["a", { x: 0, y: 0, w: 300, h: 200 }],
    ["b", { x: 400, y: 0, w: 300, h: 200 }],
    ["c", { x: 0, y: 1000, w: 300, h: 200 }],
  ])
  const groups = [{ group: "g1", panels: ["a", "b"] }]

  it("joins the group whose frame holds the point, between its panels too", () => {
    expect(groupAt({ x: 350, y: 100 }, groups, rects)).toBe("g1")
  })

  it("joins none when the point is outside every frame", () => {
    expect(groupAt({ x: 350, y: 600 }, groups, rects)).toBeUndefined()
    expect(groupAt({ x: 100, y: 1100 }, groups, rects)).toBeUndefined()
  })
})
