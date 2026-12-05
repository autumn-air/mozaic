import { describe, expect, it } from "vitest"
import type { Block } from "../src/generated/mozaic_ui.ts"
import { CHECK_STATES, foldedAfter } from "../src/renderer/section.ts"

const text = (value: string): Block => ({ _tag: "text", value })

describe("a section's fold", () => {
  it("hides the blocks after it that it names, as many as there are", () => {
    const blocks = [text("head"), text("1"), text("2"), text("3")]
    expect(foldedAfter({ folds: 2 }, blocks, 0)).toBe(2)
    expect(foldedAfter({ folds: 9 }, blocks, 0)).toBe(3)
    expect(foldedAfter({ folds: 2 }, blocks, 3)).toBe(0)
  })

  it("has none when it names none", () => {
    expect(foldedAfter({ folds: null }, [text("head"), text("1")], 0)).toBe(0)
  })
})

describe("a checklist's marks", () => {
  it("draw each tone as a run state", () => {
    expect(CHECK_STATES).toEqual({ ok: "done", bad: "failed", warn: "waiting", info: "working", idle: "idle" })
  })
})
