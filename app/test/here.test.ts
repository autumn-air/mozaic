import { describe, expect, it } from "vitest"
import type { Workspace } from "../src/generated/mozaic_workspace.ts"
import { hereOf, nearby } from "../src/renderer/here.ts"

const workspace: Workspace = {
  workspace: "main",
  name: "Main",
  glyph: "◆",
  color: "peach",
  panels: [
    { panel: "terminal:1", kind: "mozaic:terminal" },
    { panel: "file:1", kind: "mozaic:file" },
  ],
  groups: [],
  folders: ["/Users/me/web", "/Users/me/Notes"],
}

describe("where you are, for an app that asks", () => {
  it("lists the workspace's panels with each one's title, its folder, and whether it's in front", () => {
    const abouts = new Map([
      ["terminal:1", { cwd: "/Users/me/web", key: null, name: null }],
      ["file:1", { cwd: null, key: "/Users/me/web/README.md", name: null }],
    ])
    const titleOf = (kind: string) => (kind === "mozaic:file" ? "README.md" : "web")
    expect(nearby(workspace, { abouts, front: ["file:1"], titleOf })).toEqual([
      { panel: "terminal:1", kind: "mozaic:terminal", title: "web", folder: "/Users/me/web", front: false },
      { panel: "file:1", kind: "mozaic:file", title: "README.md", folder: null, front: true },
    ])
    expect(nearby(undefined, { abouts, front: [], titleOf })).toEqual([])
  })

  it("carries the workspace's folders, as its Files shows them, or none outside a workspace", () => {
    const around = { abouts: new Map(), front: [], titleOf: () => "" }
    expect(hereOf(workspace, around, null, "/Users/me").folders).toEqual(["/Users/me/web", "/Users/me/Notes"])
    expect(hereOf(undefined, around, null, "/Users/me").folders).toBeNull()
  })
})
