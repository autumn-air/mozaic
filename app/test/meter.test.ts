import { describe, expect, it } from "vitest"
import type { Meter } from "../src/generated/mozaic_ui.ts"
import { detailed, fractionUsed, measured, PIE_FROM } from "../src/renderer/meter.ts"

const usage = (used: number, cost: number | null = null): Meter => ({
  used: BigInt(used),
  size: 1_000_000n,
  cost: cost === null ? null : { amount: cost, currency: "USD" },
  breakdown: null,
})

const meter = measured

describe("the context meter", () => {
  it("keeps the exact count and cost for hover", () => {
    const hovered = meter(usage(180_412, 0.42))
    expect(hovered.title).toBe("180,412 of 1,000,000 tokens · 82% left · $0.42 API cost")
    expect(meter(usage(15)).title).toBe("15 of 1,000,000 tokens · 100% left")
  })

  it("breaks the cost down on hover, one line to a part", () => {
    const broken: Meter = {
      ...usage(180_412, 4.3),
      breakdown: [
        { label: "This session", cost: { amount: 1.2, currency: "USD" } },
        { label: "2 subagents", cost: { amount: 2.9, currency: "USD" } },
        { label: "Earlier runs", cost: { amount: 0.2, currency: "USD" } },
      ],
    }
    expect(meter(broken).title).toBe(
      "180,412 of 1,000,000 tokens · 82% left · $4.30 API cost\nThis session: $1.20\n2 subagents: $2.90\nEarlier runs: $0.20",
    )
    expect(meter({ ...usage(15, 0.5), breakdown: [] }).title).toBe(
      "15 of 1,000,000 tokens · 100% left · $0.50 API cost",
    )
  })

  it("warns at a fifth left and alarms at a tenth", () => {
    expect(meter(usage(790_000)).tone).toBe("muted")
    expect(meter(usage(800_000)).tone).toBe("warn")
    expect(meter(usage(900_000)).tone).toBe("bad")
  })
})

describe("the context pie and the menu's details", () => {
  it("is drawn from half full", () => {
    expect(fractionUsed(499_999, 1_000_000) < PIE_FROM).toBe(true)
    expect(fractionUsed(500_000, 1_000_000) < PIE_FROM).toBe(false)
    expect(fractionUsed(5, 0)).toBe(0)
  })

  it("says what is left, the tokens, and the cost with each line of it", () => {
    const whole: Meter = {
      ...usage(583_120, 4.12),
      breakdown: [
        { label: "This session", cost: { amount: 2.31, currency: "USD" } },
        { label: "Earlier runs", cost: { amount: 0.75, currency: "USD" } },
      ],
    }
    expect(detailed(whole)).toEqual({
      used: 583_120,
      size: 1_000_000,
      left: 42,
      tokens: "583k of 1M tokens",
      cost: "$4.12",
      lines: [
        { label: "This session", cost: "$2.31" },
        { label: "Earlier runs", cost: "$0.75" },
      ],
    })
    expect(detailed(usage(15)).cost).toBeNull()
  })
})
