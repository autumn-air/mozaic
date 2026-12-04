import { describe, expect, it } from "vitest"
import type { Workspace } from "../src/generated/mozaic_workspace.ts"
import { byGroup, byWorkspace, heldElsewhere, showingInFront, toneRank } from "../src/renderer/grouping.ts"

const workspace = (id: string, panels: readonly string[]): Workspace => ({
  workspace: id,
  name: id,
  glyph: "◆",
  color: "peach",
  panels: panels.map((panel) => ({ panel, kind: "mozaic:terminal" })),
  groups: [],
  folders: [],
})

const row = (label: string, panel: string | null) => ({ label, panel })

describe("rows placed by where their panels are", () => {
  const workspaces = [workspace("main", ["terminal:1"]), workspace("forms", ["terminal:2", "terminal:1"])]

  it("group under each workspace holding their panel, the open one first and in their own order, then the rest", () => {
    const rows = [row("ask", "terminal:1"), row("built", "terminal:2"), row("pr", null)]
    const groups = byWorkspace(rows, (each) => each, workspaces, "forms")
    expect(
      groups.map(({ workspace, items }) => [workspace?.workspace ?? null, items.map(({ label }) => label)]),
    ).toEqual([
      ["forms", ["ask", "built"]],
      ["main", ["ask"]],
      [null, ["pr"]],
    ])
  })

  it("put rows in no workspace first when one is in a worse tone than any workspace's rows", () => {
    const toned = (label: string, panel: string | null, tone: "bad" | "info") => ({ label, panel, tone })
    const rank = ({ tone }: { tone: "bad" | "info" }) => toneRank(tone)
    const order = (rows: readonly ReturnType<typeof toned>[]) =>
      byWorkspace(rows, (each) => each, workspaces, "forms", rank).map(({ workspace }) => workspace?.workspace ?? null)
    expect(order([toned("ask", "terminal:2", "info"), toned("limit", null, "bad")])).toEqual([null, "forms"])
    expect(order([toned("ask", "terminal:2", "bad"), toned("limit", null, "bad")])).toEqual(["forms", null])
    expect(order([toned("ask", "terminal:2", "bad"), toned("warned", null, "info")])).toEqual(["forms", null])
    expect(toneRank(null)).toBeGreaterThan(toneRank("idle"))
  })

  it("are elsewhere only when no workspace in front holds their panel or is the one named, so a panel opened beside one joins that workspace without bringing it in front", () => {
    const elsewhere = (panel: string | null, current: string) => heldElsewhere(workspaces, current, panel)?.workspace
    expect(elsewhere("terminal:2", "main")).toBe("forms")
    expect(elsewhere("terminal:1", "main")).toBeUndefined()
    expect(elsewhere("terminal:1", "forms")).toBeUndefined()
    expect(elsewhere("terminal:9", "main")).toBeUndefined()
    expect(elsewhere(null, "main")).toBeUndefined()
    expect(heldElsewhere(workspaces, "main", null, "forms")?.workspace).toBe("forms")
    expect(heldElsewhere(workspaces, "main", "forms", "forms")?.workspace).toBe("forms")
    expect(heldElsewhere(workspaces, "forms", "forms", "forms")).toBeUndefined()
  })

  it("count as in front only when their panel is", () => {
    const front = ["terminal:1"]
    expect(showingInFront("terminal:1", front)).toBe(true)
    expect(showingInFront("terminal:2", front)).toBe(false)
    expect(showingInFront(null, front)).toBe(false)
  })
})

describe("rows under their own groups", () => {
  it("keep the order each group first appears in, and each row's order within it", () => {
    const rows = [
      { label: "devtools", group: "Needs you" },
      { label: "pr-watch", group: "Yours" },
      { label: "git", group: "Needs you" },
      { label: "agent", group: "Core" },
      { label: "loose", group: null },
    ]
    const grouped = byGroup(rows, (row) => row.group).map(({ group, items }) => [
      group,
      items.map(({ label }) => label),
    ])
    expect(grouped).toEqual([
      ["Needs you", ["devtools", "git"]],
      ["Yours", ["pr-watch"]],
      ["Core", ["agent"]],
      [null, ["loose"]],
    ])
  })
})
