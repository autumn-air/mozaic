import { describe, expect, it } from "vitest"
import { noted, ranAs } from "../src/renderer/scratch.ts"

describe("scratch", () => {
  it("quote what you type for the command", () => {
    expect(ranAs("mozaic http", `POST :3000/users {"name": "O'Hara"}`)).toBe(
      `mozaic http 'POST :3000/users {"name": "O'\\''Hara"}'`,
    )
  })

  it("dates a note's entry", () => {
    expect(noted("  fix slot 2  ", new Date(2026, 10, 13, 10, 42))).toMatch(/^\n## .+2026.+\n\nfix slot 2\n$/)
  })
})
