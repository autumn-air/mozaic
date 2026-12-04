import { describe, expect, it } from "vitest"
import type { Workspace } from "../src/generated/mozaic_workspace.ts"
import { adding, elsewhere, includable, ownPanels, pooled } from "../src/renderer/pool.ts"

const workspace = (id: string, panels: readonly string[]): Workspace => ({
  workspace: id,
  name: id,
  glyph: "◆",
  color: "peach",
  panels: panels.map((panel) => ({ panel, kind: panel.startsWith("file") ? "mozaic:file" : "mozaic:terminal" })),
  groups: [],
  folders: [],
})

const workspaces = [
  workspace("finance", ["api", "acme", "file:plan"]),
  workspace("forms", ["acme", "ui"]),
  workspace("notes", ["file:todo"]),
]

const all = () => true

describe("the panel pool", () => {
  it("knows when another workspace still has a panel", () => {
    expect(elsewhere(workspaces, "finance", "acme")).toBe(true)
    expect(elsewhere(workspaces, "finance", "api")).toBe(false)
    expect(elsewhere(workspaces, "forms", "acme")).toBe(true)
  })

  it("lists each panel once with every workspace that has it", () => {
    expect(pooled(workspaces).map(({ panel, owners }) => [panel, owners.map((owner) => owner.workspace)])).toEqual([
      ["api", ["finance"]],
      ["acme", ["finance", "forms"]],
      ["file:plan", ["finance"]],
      ["ui", ["forms"]],
      ["file:todo", ["notes"]],
    ])
  })

  it("offers the panels a workspace doesn't have, shared ones first, then by the one workspace that has them", () => {
    const offered = includable(workspaces, "notes", all)
    expect(offered.shared.map(({ panel }) => panel)).toEqual(["acme"])
    expect(
      offered.byWorkspace.map(({ workspace, panels }) => [workspace.workspace, panels.map(({ panel }) => panel)]),
    ).toEqual([
      ["finance", ["api", "file:plan"]],
      ["forms", ["ui"]],
    ])
  })

  it("leaves out what's already here and what doesn't match", () => {
    const offered = includable(workspaces, "forms", ({ panel }) => panel !== "api")
    expect(offered.shared).toEqual([])
    expect(
      offered.byWorkspace.map(({ workspace, panels }) => [workspace.workspace, panels.map(({ panel }) => panel)]),
    ).toEqual([
      ["finance", ["file:plan"]],
      ["notes", ["file:todo"]],
    ])
    expect(includable([workspace("only", ["a"])], "only", all)).toEqual({ shared: [], byWorkspace: [] })
  })

  it("always makes a new panel unless told otherwise", () => {
    expect(adding("alwaysNew", workspaces, "notes", "mozaic:terminal", all)).toEqual({ kind: "new" })
  })

  it("offers the existing panels of a kind when there are some elsewhere", () => {
    expect(adding("newOrExisting", workspaces, "notes", "mozaic:terminal", all)).toEqual({ kind: "pick" })
    expect(adding("newOrExisting", workspaces, "forms", "mozaic:file", all)).toEqual({ kind: "pick" })
    expect(adding("newOrExisting", [workspace("only", ["a"])], "only", "mozaic:terminal", all)).toEqual({
      kind: "new",
    })
  })

  it("keeps one shared panel: goes to it here, includes it from elsewhere, or makes the first", () => {
    expect(adding("oneShared", workspaces, "forms", "mozaic:terminal", all)).toEqual({ kind: "here", panel: "acme" })
    const included = adding("oneShared", workspaces, "notes", "mozaic:terminal", all)
    expect(included.kind === "include" && included.panel.panel).toBe("api")
    expect(adding("oneShared", workspaces, "forms", "mozaic:file", ({ panel }) => panel === "file:new")).toEqual({
      kind: "new",
    })
    const file = adding("oneShared", workspaces, "forms", "mozaic:file", ({ panel }) => panel === "file:todo")
    expect(file.kind === "include" && file.panel.panel).toBe("file:todo")
  })
})

describe("closing a workspace", () => {
  it("closes only the panels no other workspace holds", () => {
    expect(ownPanels(workspaces, "finance").map(({ panel }) => panel)).toEqual(["api", "file:plan"])
    expect(ownPanels(workspaces, "forms").map(({ panel }) => panel)).toEqual(["ui"])
    expect(ownPanels(workspaces, "gone")).toEqual([])
  })
})
