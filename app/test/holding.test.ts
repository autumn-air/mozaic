import { describe, expect, it } from "vitest"
import { GETTING_READY, HOLD_AFTER_MS, holdDelay, isHeld } from "../src/renderer/holding.ts"

describe("the line shown while the first message is held", () => {
  it("says your agent is getting ready", () => {
    expect(GETTING_READY).toBe("Getting your agent ready…")
  })

  it("stays hidden for a message that is not waiting, and for one answered at once", () => {
    expect(isHeld(undefined, 5_000)).toBe(false)
    expect(isHeld(1_000, 1_000 + HOLD_AFTER_MS - 1)).toBe(false)
  })

  it("shows once the message has waited past the pause that ordinary sends finish within", () => {
    expect(isHeld(1_000, 1_000 + HOLD_AFTER_MS)).toBe(true)
    expect(isHeld(1_000, 60_000)).toBe(true)
  })

  it("waits only the rest of the pause before showing it", () => {
    expect(holdDelay(1_000, 1_000)).toBe(HOLD_AFTER_MS)
    expect(holdDelay(1_000, 1_100)).toBe(HOLD_AFTER_MS - 100)
    expect(holdDelay(1_000, 9_000)).toBe(0)
  })
})
