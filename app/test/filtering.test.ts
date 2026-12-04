import { describe, expect, it } from "vitest"
import type { ListEntry } from "../src/generated/mozaic_ui.ts"
import { counted, EVERYTHING, kept, ofEntry } from "../src/renderer/filtering.ts"

const entry = (label: string, detail: string, tags: readonly string[]): ListEntry => ({
  row: { tone: null, label, detail, panel: null },
  actions: [],
  key: null,
  glyph: null,
  color: null,
  current: false,
  open: null,
  rename: null,
  menu: [],
  workspace: null,
  icon: null,
  controls: [],
  badges: [],
  edge: null,
  tags,
  group: null,
  mark: null,
})

const entries = [
  entry("git", "Follows each terminal's repo", ["yours", "customized"]),
  entry("pr-watch", "Your open pull requests", ["yours"]),
  entry("terminal", "Folds your shells into sessions", ["core"]),
]

const labels = (narrowing: Parameters<typeof kept>[0]) =>
  entries.filter((each) => kept(narrowing)(ofEntry(each))).map(({ row }) => row.label)

describe("a filter over a listing", () => {
  it("keeps rows whose label or detail has the text, in any case", () => {
    expect(labels(EVERYTHING)).toEqual(["git", "pr-watch", "terminal"])
    expect(labels({ text: "PULL", tag: null })).toEqual(["pr-watch"])
    expect(labels({ text: "  git ", tag: null })).toEqual(["git"])
  })

  it("keeps rows tagged with the chip, within what the text keeps", () => {
    expect(labels({ text: "", tag: "yours" })).toEqual(["git", "pr-watch"])
    expect(labels({ text: "repo", tag: "yours" })).toEqual(["git"])
    expect(labels({ text: "", tag: "linked" })).toEqual([])
  })

  it("counts every chip's rows within what the text keeps, with All first", () => {
    const filter = {
      placeholder: "Search",
      chips: [
        { label: "Yours", tag: "yours", tone: null },
        { label: "Needs you", tag: "needs-you", tone: "bad" as const },
      ],
    }
    expect(counted(filter, entries.map(ofEntry), "").map(({ label, count }) => [label, count])).toEqual([
      ["All", 3],
      ["Yours", 2],
      ["Needs you", 0],
    ])
    expect(counted(filter, entries.map(ofEntry), "shell").map(({ count }) => count)).toEqual([1, 0, 0])
  })
})
