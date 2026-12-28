import { describe, expect, it } from "vitest"
import type { Action, Fact, Facts, Table } from "../src/generated/mozaic_ui.ts"
import {
  foldedAfterFirst,
  isNarrow,
  leftOut,
  startsClosed,
  statLine,
  tableCards,
  yields,
} from "../src/renderer/narrow.ts"

const action = (label: string): Action => ({
  label,
  request: "x/do",
  payload: "{}",
  strm: null,
  confirm: null,
  emphasis: null,
  icon: null,
  hint: null,
})

const fact = (label: string, value: string, rest: Partial<Fact> = {}): Fact => ({
  label,
  value,
  tone: null,
  quoted: null,
  detail: null,
  was: null,
  aside: null,
  change: null,
  ...rest,
})

const facts = (shown: readonly Fact[], rows: boolean | null = null): Facts => ({ title: "Size", facts: shown, rows })

describe("actions in a narrow panel", () => {
  it("keep the primary and fold the rest under ⋯", () => {
    expect(foldedAfterFirst(action("Approve"), [action("Ask…"), action("Open")]).map(({ label }) => label)).toEqual([
      "Ask…",
      "Open",
    ])
  })

  it("keep the first action when there's no primary", () => {
    expect(foldedAfterFirst(null, [action("Ask…"), action("Open"), action("Copy")]).map(({ label }) => label)).toEqual([
      "Open",
      "Copy",
    ])
  })

  it("fold nothing when there's only one", () => {
    expect(foldedAfterFirst(null, [action("Ask…")])).toEqual([])
    expect(foldedAfterFirst(action("Approve"), [])).toEqual([])
    expect(foldedAfterFirst(null, [])).toEqual([])
  })
})

describe("facts in a narrow panel", () => {
  it("read as one line of stats when every value is short", () => {
    expect(statLine(facts([fact("Files", "15"), fact("Lines", "+1,088 / −7"), fact("Commits", "9")]))).toBe(true)
  })

  it("keep label over value when a value is long", () => {
    expect(statLine(facts([fact("Files", "15"), fact("Path", "app/src/renderer/KitBlocks.tsx")]))).toBe(false)
  })

  it("keep label over value when a fact has more to it than a value", () => {
    expect(statLine(facts([fact("Files", "15", { was: "12" })]))).toBe(false)
    expect(statLine(facts([fact("Files", "15", { detail: { label: "Why", text: "Because" } })]))).toBe(false)
    expect(statLine(facts([fact("Model", "opus", { quoted: true })]))).toBe(false)
  })

  it("keep label over value when drawn as rows or empty", () => {
    expect(statLine(facts([fact("Files", "15")], true))).toBe(false)
    expect(statLine(facts([]))).toBe(false)
  })
})

const table = (columns: readonly string[], rows: readonly (readonly string[])[]): Table => ({
  columns,
  rows,
  cells: null,
  sortable: null,
  sorted: null,
  selectable: null,
})

describe("a table in a narrow panel", () => {
  it("turns into cards titled by the first column when it reads as a name", () => {
    const files = table(
      ["File", "What changed"],
      [
        ["settings-section.ts", "optional labels"],
        ["run-banner.component.ts", "the banner"],
      ],
    )
    expect(tableCards(files)).toEqual({ cards: true, labelled: false })
  })

  it("labels each value when there are more than two columns", () => {
    const files = table(["File", "Lines", "Tests"], [["run-banner.component.ts", "+88", "2"]])
    expect(tableCards(files)).toEqual({ cards: true, labelled: true })
  })

  it("keeps the table and scrolls it when the first column is numbers", () => {
    const counts = table(
      ["Lines", "File"],
      [
        ["+412", "settings-section-page.component.ts"],
        ["88", "run-banner.component.ts"],
        ["1,204", "x.ts"],
        ["3.5%", "y.ts"],
      ],
    )
    expect(tableCards(counts)).toEqual({ cards: false, labelled: false })
  })

  it("keeps a table of one column", () => {
    expect(tableCards(table(["Name"], [["a"], ["b"]]))).toEqual({ cards: false, labelled: false })
  })

  it("keeps an empty table", () => {
    expect(tableCards(table(["File", "What"], []))).toEqual({ cards: false, labelled: false })
  })
})

describe("what a narrow panel leaves out", () => {
  it("is narrow under 360 points, once it has a width", () => {
    expect(isNarrow(359)).toBe(true)
    expect(isNarrow(360)).toBe(false)
    expect(isNarrow(0)).toBe(false)
  })

  it("starts a fold closed when it says so, or when it's fold and the panel is narrow", () => {
    expect(startsClosed(true, null, false)).toBe(true)
    expect(startsClosed(null, "fold", true)).toBe(true)
    expect(startsClosed(null, "fold", false)).toBe(false)
    expect(startsClosed(null, "keep", true)).toBe(false)
    expect(startsClosed(false, "fold", true)).toBe(true)
  })

  it("measures the panel only for a block that may fold or drop", () => {
    expect(yields("fold")).toBe(true)
    expect(yields("drop")).toBe(true)
    expect(yields("keep")).toBe(false)
    expect(yields(null)).toBe(false)
  })

  it("leaves out only what's drop, and only when narrow", () => {
    expect(leftOut("drop", true)).toBe(true)
    expect(leftOut("drop", false)).toBe(false)
    expect(leftOut("fold", true)).toBe(false)
    expect(leftOut(null, true)).toBe(false)
  })
})
