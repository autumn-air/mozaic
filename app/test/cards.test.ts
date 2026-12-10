import { describe, expect, it } from "vitest"
import type { Block, Card } from "../src/generated/mozaic_ui.ts"
import { heldAfter, onRail } from "../src/renderer/cards.ts"

const card = (holds: number, rail = false): Block => ({
  _tag: "card",
  holds,
  person: null,
  title: "Description",
  path: null,
  said: null,
  badges: [],
  label: null,
  color: null,
  actions: [],
  rail,
  priority: null,
})
const text = (value: string): Block => ({ _tag: "text", value })

describe("cards", () => {
  it("hold the blocks after them, as many as there are", () => {
    const blocks = [card(2), text("a"), text("b"), text("after")]
    expect(heldAfter(blocks[0] as Card, blocks, 0)).toBe(2)
    expect(heldAfter({ holds: 9 }, blocks, 0)).toBe(3)
    expect(heldAfter({ holds: 2 }, blocks, 3)).toBe(0)
  })

  it("sit on the timeline when they're on the rail, as events always do", () => {
    expect(onRail(card(0, true))).toBe(true)
    expect(onRail(card(0))).toBe(false)
    expect(onRail({ _tag: "event", tone: "ok", person: "Ada Lovelace", text: "approved", when: null })).toBe(true)
    expect(onRail(text("a"))).toBe(false)
  })
})
