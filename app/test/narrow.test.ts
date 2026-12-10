import { describe, expect, it } from "vitest"
import type { Action, Fact, Facts } from "../src/generated/mozaic_ui.ts"
import { foldedAfterFirst, statLine } from "../src/renderer/narrow.ts"

const action = (label: string): Action => ({ label, request: "x/do", payload: "{}", strm: null, confirm: null })

const fact = (label: string, value: string, rest: Partial<Fact> = {}): Fact => ({
  label,
  value,
  tone: null,
  quoted: null,
  detail: null,
  was: null,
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
