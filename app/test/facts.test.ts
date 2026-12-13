import { describe, expect, it } from "vitest"
import type { Block, Fact } from "../src/generated/mozaic_ui.ts"
import { besideOthers, valueClass } from "../src/renderer/facts.ts"

const fact = (rest: Partial<Fact> = {}): Fact => ({
  label: "Root",
  value: "Dockable panel",
  tone: null,
  quoted: null,
  detail: null,
  was: null,
  aside: null,
  change: null,
  ...rest,
})

const facts = (rows: boolean | null): Block => ({ _tag: "facts", title: "Answered · 1 question", facts: [], rows })

describe("facts", () => {
  it("draw a value in its tone, in italics when it's someone's own words", () => {
    expect(valueClass(fact())).toBeUndefined()
    expect(valueClass(fact({ tone: "idle" }))).toBe("idle")
    expect(valueClass(fact({ quoted: true }))).toBe("quoted")
    expect(valueClass(fact({ tone: "warn", quoted: true }))).toBe("warn quoted")
  })

  it("sit beside the cards around them unless drawn as rows", () => {
    expect(besideOthers(facts(null))).toBe(true)
    expect(besideOthers(facts(false))).toBe(true)
    expect(besideOthers(facts(true))).toBe(false)
    expect(besideOthers({ _tag: "text", value: "Asking in rounds" })).toBe(false)
  })
})
