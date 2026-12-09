// @vitest-environment jsdom
import { describe, expect, it } from "vitest"
import type { Panel } from "../src/generated/mozaic_ui.ts"
import type { OfferedPanel } from "../src/renderer/atoms.ts"
import { newPanelEntries, RECENT_KINDS, rememberedKinds } from "../src/renderer/newPanelMenu.ts"
import { isRule, type MenuAction } from "../src/renderer/textMenu.ts"

const offered = (kind: string, title: string, extra: Partial<Panel> = {}): OfferedPanel => ({
  pkg: kind,
  kind,
  panel: {
    title,
    label: null,
    icon: null,
    ask: null,
    sheet: null,
    ...extra,
  } as unknown as Panel,
})

const kinds = new Map(
  [
    offered("terminal", "Terminal", { label: "New terminal", icon: "terminal" }),
    offered("file", "File", { label: "Open a file…", icon: "file" }),
    offered("web", "Web page", { label: "Open a web page…", icon: "globe" }),
    offered("status", "Status board"),
    offered("feedback", "Send feedback", { label: "Send feedback…" }),
  ].map((each) => [each.kind, each]),
)

const labels = (entries: ReturnType<typeof newPanelEntries>) =>
  entries.map((entry) => (isRule(entry) ? "---" : entry.label))

describe("the New panel menu", () => {
  it("lists every kind A to Z by its label, then a rule and Panel types…, when nothing has been made yet", () => {
    const entries = newPanelEntries(
      kinds,
      [],
      () => {},
      () => {},
    )
    expect(labels(entries)).toEqual([
      "New Status board",
      "New terminal",
      "Open a file…",
      "Open a web page…",
      "Send feedback…",
      "---",
      "Panel types…",
    ])
  })

  it("puts the kinds made last first, newest first, then a rule, then every kind again", () => {
    const entries = newPanelEntries(
      kinds,
      ["web", "terminal"],
      () => {},
      () => {},
    )
    expect(labels(entries).slice(0, 4)).toEqual(["Open a web page…", "New terminal", "---", "New Status board"])
    expect(labels(entries)).toHaveLength(2 + 1 + 5 + 1 + 1)
  })

  it("leaves out remembered kinds that are no longer installed", () => {
    const entries = newPanelEntries(
      kinds,
      ["gone", "file"],
      () => {},
      () => {},
    )
    expect(labels(entries).slice(0, 3)).toEqual(["Open a file…", "---", "New Status board"])
  })

  it("gives each kind its icon and none to a kind without one", () => {
    const actions = newPanelEntries(
      kinds,
      [],
      () => {},
      () => {},
    ).filter((entry): entry is MenuAction => !isRule(entry))
    expect(actions.map(({ label, icon }) => [label, icon])).toContainEqual(["Open a web page…", "globe"])
    expect(actions.find(({ label }) => label === "New Status board")?.icon).toBeNull()
  })

  it("chooses the kind a row is for, and opens Panel types… from the last row", () => {
    const chosen: string[] = []
    let typed = 0
    const entries = newPanelEntries(
      kinds,
      [],
      (each) => chosen.push(each.kind),
      () => typed++,
    )
    const rows = entries.filter((entry): entry is MenuAction => !isRule(entry))
    rows.find(({ label }) => label === "Open a file…")?.run()
    rows.at(-1)?.run()
    expect(chosen).toEqual(["file"])
    expect(typed).toBe(1)
  })

  it("leaves out a bare kind, such as a diagram, even when it was made last", () => {
    const withDiagram = new Map([...kinds, ["diagram", offered("diagram", "Diagram", { bare: true })]])
    const entries = newPanelEntries(
      withDiagram,
      ["diagram", "file"],
      () => {},
      () => {},
    )
    expect(labels(entries)).not.toContain("New Diagram")
    expect(labels(entries).slice(0, 2)).toEqual(["Open a file…", "---"])
  })

  it("shows only Panel types… when no extension offers a panel", () => {
    expect(
      labels(
        newPanelEntries(
          new Map(),
          ["file"],
          () => {},
          () => {},
        ),
      ),
    ).toEqual(["Panel types…"])
  })
})

describe("the kinds she made last", () => {
  it("keeps the newest first, each once, and only the last three", () => {
    expect(rememberedKinds([], "a")).toEqual(["a"])
    expect(rememberedKinds(["a", "b"], "b")).toEqual(["b", "a"])
    const many = ["a", "b", "c", "d"].reduce(rememberedKinds, [] as readonly string[])
    expect(many).toEqual(["d", "c", "b"])
    expect(many).toHaveLength(RECENT_KINDS)
  })
})
