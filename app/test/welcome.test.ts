import { describe, expect, it } from "vitest"
import { FIRST_SIZES, firstPlaces, GROUPS, STEPS, stepsIn, welcomeDue } from "../src/renderer/welcome.ts"

describe("the Welcome guide", () => {
  it("opens once, on a profile that started fresh", () => {
    expect(welcomeDue("2026-11-23", false)).toBe(true)
    expect(welcomeDue("2026-11-23", true)).toBe(false)
    expect(welcomeDue("", false)).toBe(false)
  })

  it("has six steps, each with its own title and Show me", () => {
    expect(STEPS).toHaveLength(6)
    expect(new Set(STEPS.map(({ show }) => show)).size).toBe(6)
    expect(new Set(STEPS.map(({ title }) => title)).size).toBe(6)
  })

  it("groups them as use it, then change it", () => {
    expect(GROUPS).toEqual(["Use it", "Change it"])
    expect(stepsIn("Use it").map(({ show }) => show)).toEqual(["terminal", "claude", "palette"])
    expect(stepsIn("Change it").map(({ show }) => show)).toEqual(["extension", "customize", "new"])
  })

  it("says your agent and promises no automatic offer", () => {
    const words = STEPS.map(({ title, how }) => `${title} ${how}`).join(" ")
    expect(words).not.toContain("Claude")
    expect(words).toContain("you can offer it back")
  })

  it("puts the terminal and Welcome side by side from the origin", () => {
    const { terminal, welcome } = firstPlaces()
    expect(terminal).toEqual({ x: 0, y: 0, ...FIRST_SIZES.terminal })
    expect(welcome.w).toBe(FIRST_SIZES.welcome.w)
    expect(welcome.y).toBe(0)
    expect(welcome.x).toBeGreaterThanOrEqual(terminal.w)
  })
})
