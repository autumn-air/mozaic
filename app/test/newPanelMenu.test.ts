// @vitest-environment jsdom
import { describe, expect, it } from "vitest"
import type { Panel } from "../src/generated/mozaic_ui.ts"
import type { OfferedPanel } from "../src/renderer/atoms.ts"
import { newPanelEntries, RECENT_KINDS, rememberedKinds, sectionedLabel } from "../src/renderer/newPanelMenu.ts"
import { isRule, isSection, type MenuAction } from "../src/renderer/textMenu.ts"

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
    offered("notes", "Notes", { label: "Sketch notes…" }),
  ].map((each) => [each.kind, each]),
)

const labels = (entries: ReturnType<typeof newPanelEntries>) =>
  entries.map((entry) => (isRule(entry) ? "---" : isSection(entry) ? `# ${entry.section}` : entry.label))

describe("the New panel menu", () => {
  it("lists every kind under New, Open, and Send, A to Z, then a rule and Panel types…, when nothing has been made yet", () => {
    const entries = newPanelEntries(
      kinds,
      [],
      () => {},
      () => {},
    )
    expect(labels(entries)).toEqual([
      "Sketch notes…",
      "# New",
      "Status board",
      "Terminal",
      "# Open",
      "A file…",
      "A web page…",
      "---",
      "Panel types…",
    ])
  })

  it("sends a Send line under Send, with the label's first word dropped", () => {
    const withSend = new Map([...kinds, ["send", offered("send", "Send to", { label: "Send to…" })]])
    const entries = newPanelEntries(
      withSend,
      [],
      () => {},
      () => {},
    )
    expect(labels(entries).slice(-4)).toEqual(["# Send", "To…", "---", "Panel types…"])
  })

  it("shows the keys of the kinds that have them", () => {
    const entries = newPanelEntries(
      kinds,
      [],
      () => {},
      () => {},
      (kind) => ({ terminal: "⌘T", file: "⌘O" })[kind] ?? null,
    )
    const rows = entries.filter((entry): entry is MenuAction => !isRule(entry) && !isSection(entry))
    expect(rows.map(({ label, shortcut }) => [label, shortcut])).toEqual([
      ["Sketch notes…", null],
      ["Status board", null],
      ["Terminal", "⌘T"],
      ["A file…", "⌘O"],
      ["A web page…", null],
      ["Panel types…", undefined],
    ])
  })

  it("puts the kinds made last first, newest first, then a rule, then every kind again", () => {
    const entries = newPanelEntries(
      kinds,
      ["web", "terminal"],
      () => {},
      () => {},
    )
    expect(labels(entries).slice(0, 4)).toEqual(["Open a web page…", "New terminal", "---", "Sketch notes…"])
    expect(labels(entries)).toHaveLength(2 + 1 + 1 + 1 + 2 + 1 + 2 + 1 + 1)
  })

  it("leaves out remembered kinds that are no longer installed", () => {
    const entries = newPanelEntries(
      kinds,
      ["gone", "file"],
      () => {},
      () => {},
    )
    expect(labels(entries).slice(0, 3)).toEqual(["Open a file…", "---", "Sketch notes…"])
  })

  it("gives each kind its icon and none to a kind without one", () => {
    const actions = newPanelEntries(
      kinds,
      [],
      () => {},
      () => {},
    ).filter((entry): entry is MenuAction => !isRule(entry) && !isSection(entry))
    expect(actions.map(({ label, icon }) => [label, icon])).toContainEqual(["A web page…", "globe"])
    expect(actions.find(({ label }) => label === "Status board")?.icon).toBeNull()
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
    const rows = entries.filter((entry): entry is MenuAction => !isRule(entry) && !isSection(entry))
    rows.find(({ label }) => label === "A file…")?.run()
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
    expect(labels(entries)).not.toContain("Diagram")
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

describe("a label's section", () => {
  it("is its first word when that is New, Open, or Send, and the rest begins with a capital", () => {
    expect(sectionedLabel("New terminal")).toEqual({ section: "New", label: "Terminal" })
    expect(sectionedLabel("Open a folder…")).toEqual({ section: "Open", label: "A folder…" })
    expect(sectionedLabel("Send to…")).toEqual({ section: "Send", label: "To…" })
    expect(sectionedLabel("Sketch notes…")).toEqual({ section: null, label: "Sketch notes…" })
    expect(sectionedLabel("Newsroom")).toEqual({ section: null, label: "Newsroom" })
  })
})
