import { describe, expect, it } from "vitest"
import { STEPS, welcomeDue } from "../src/renderer/welcome.ts"

describe("the Welcome guide", () => {
  it("opens once, on a profile that started fresh", () => {
    expect(welcomeDue("2026-11-23", false)).toBe(true)
    expect(welcomeDue("2026-11-23", true)).toBe(false)
    expect(welcomeDue("", false)).toBe(false)
  })

  it("has five steps, each showing something different", () => {
    expect(STEPS).toHaveLength(5)
    expect(new Set(STEPS.map(({ show }) => show)).size).toBe(5)
  })
})
