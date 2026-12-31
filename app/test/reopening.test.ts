import { describe, expect, it } from "vitest"
import type { Panel } from "../src/generated/mozaic_ui.ts"
import type { ClosedPanel } from "../src/generated/mozaic_workspace.ts"
import { comesBack, rejoining, spotFor, toReopen } from "../src/renderer/reopening.ts"

const closed = (panel: string, key: string | null = null, kind = "mozaic:file"): ClosedPanel => ({
  workspace: "finance",
  panel,
  kind,
  key,
  folder: null,
  name: null,
  group: null,
  x: 0,
  y: 0,
  w: 600,
  h: 400,
})

const always = () => true

const offered = (open: string | null, busy: string | null = null, folder: string | null = null, ask = null) =>
  ({ open, busy, folder, ask }) as Pick<Panel, "open" | "busy" | "folder" | "ask">

const NONE: ReadonlySet<string> = new Set()

describe("how a kind of panel comes back", () => {
  it("is the same panel again when its extension opens it with a request and nothing runs in it", () => {
    expect(comesBack(offered("open-path"))).toBe("same")
  })

  it("is a fresh one in its folder when something runs in it, such as a terminal", () => {
    expect(comesBack(offered("start", "busy", "cwd"))).toBe("fresh")
  })

  it("doesn't come back with something running and no folder, no open request, or no extension", () => {
    expect(comesBack(offered("start", "busy"))).toBeNull()
    expect(comesBack(offered(null))).toBeNull()
    expect(comesBack(undefined)).toBeNull()
  })
})

describe("the next closed panel to bring back", () => {
  it("is the one closed last", () => {
    expect(toReopen([closed("b"), closed("a")], [], NONE, always)?.panel).toBe("b")
  })

  it("skips a panel that's open again, or whose file is open in another panel", () => {
    const open = [
      { panel: "c", kind: "mozaic:file", key: null },
      { panel: "new", kind: "mozaic:file", key: "/a.rs" },
    ]
    const list = [closed("c"), closed("b", "/a.rs"), closed("a", "/b.rs")]
    expect(toReopen(list, open, NONE, always)?.panel).toBe("a")
  })

  it("takes the same key of another kind as a different thing", () => {
    const open = [{ panel: "new", kind: "mozaic:web", key: "flow" }]
    expect(toReopen([closed("a", "flow", "mozaic:diagram")], open, NONE, always)?.panel).toBe("a")
  })

  it("skips one already on its way back, and a kind that can't come back", () => {
    const list = [closed("c"), closed("b", null, "mozaic:terminal"), closed("a")]
    const reopenable = (kind: string) => kind !== "mozaic:terminal"
    expect(toReopen(list, [], new Set(["c"]), reopenable)?.panel).toBe("a")
  })

  it("is nothing when nothing is left", () => {
    expect(toReopen([], [], NONE, always)).toBeUndefined()
  })
})

describe("where a reopened panel goes", () => {
  const old = { x: 0, y: 0, w: 600, h: 400 }
  const elsewhere = ({ w, h }: { w: number; h: number }) => ({ x: 5000, y: 0, w, h })

  it("is its old place when nothing is there", () => {
    expect(spotFor(old, [{ x: 600, y: 0, w: 100, h: 100 }], elsewhere)).toEqual(old)
  })

  it("is where a new panel would go, at its old size, when something is", () => {
    expect(spotFor(old, [{ x: 599, y: 0, w: 100, h: 100 }], elsewhere)).toEqual({ x: 5000, y: 0, w: 600, h: 400 })
  })
})

describe("the group a reopened panel goes back to", () => {
  const group = { group: "g", name: "API", color: "teal", panels: ["a", "b", "c"] }
  const same = (panel: string) => panel

  it("is the one it was in while that's still there", () => {
    const held = [{ ...group, panels: ["b", "c"] }]
    expect(rejoining({ panel: "a", group }, held, ["b", "c"], same)).toEqual({ join: "g" })
  })

  it("is the one its group mates are in when the group was made again", () => {
    const held = [{ ...group, group: "h", panels: ["b", "c"] }]
    expect(rejoining({ panel: "a", group }, held, ["b", "c"], same)).toEqual({ join: "h" })
  })

  it("is made again with its name and color when it dissolved, following a mate that came back as a new panel", () => {
    const now = (panel: string) => (panel === "b" ? "b2" : panel)
    expect(rejoining({ panel: "a", group }, [], ["b2"], now)).toEqual({
      make: { name: "API", color: "teal", mates: ["b2"] },
    })
  })

  it("is nothing without a group, or with no mate left", () => {
    expect(rejoining({ panel: "a", group: null }, [], ["b"], same)).toBeNull()
    expect(rejoining({ panel: "a", group }, [], [], same)).toBeNull()
  })
})
