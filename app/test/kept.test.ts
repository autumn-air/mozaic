import { describe, expect, it } from "vitest"
import { keptOf, withKept } from "../src/renderer/kept.ts"

describe("what a terminal keeps", () => {
  it("keeps one entry per terminal and forgets a terminal's when there's nothing to keep", () => {
    const typed = withKept({}, "one", "Explain this diff")
    expect(withKept(typed, "two", "ls -la")).toEqual({ one: "Explain this diff", two: "ls -la" })
    expect(withKept(typed, "one", "Explain this diff again")).toEqual({ one: "Explain this diff again" })
    expect(withKept(typed, "one", undefined)).toEqual({})
    expect(withKept(typed, "two", undefined)).toEqual(typed)
  })

  it("forgets terminals that closed, even while the window was away", () => {
    const modes = { one: { mode: "field" }, two: { mode: "search" }, gone: { mode: "field" } }
    expect(keptOf(modes, ["one", "two", "three"])).toEqual({ one: { mode: "field" }, two: { mode: "search" } })
    expect(keptOf(modes, [])).toEqual({})
  })
})
