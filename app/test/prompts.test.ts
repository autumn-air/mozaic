import { describe, expect, it } from "vitest"
import { onFirstLine, onLastLine, recalled, unsentAfterSending } from "../src/renderer/prompts.ts"

describe("prompt history", () => {
  it("walks back through older prompts and forward to the draft", () => {
    const asked = ["newest", "older"]
    expect(recalled(asked, undefined, 1)).toBe(0)
    expect(recalled(asked, 0, 1)).toBe(1)
    expect(recalled(asked, 1, 1)).toBe(1)
    expect(recalled(asked, 1, -1)).toBe(0)
    expect(recalled(asked, 0, -1)).toBeUndefined()
    expect(recalled(asked, undefined, -1)).toBeUndefined()
    expect(recalled([], undefined, 1)).toBeUndefined()
  })

  it("leaves ↑ and ↓ to the caret inside a prompt of several lines", () => {
    expect(onFirstLine("one\ntwo", 2)).toBe(true)
    expect(onFirstLine("one\ntwo", 5)).toBe(false)
    expect(onLastLine("one\ntwo", 5)).toBe(true)
    expect(onLastLine("one\ntwo", 2)).toBe(false)
  })

  it("empties a draft once it's sent, keeping what was typed while it was sending", () => {
    expect(unsentAfterSending("Explain this diff", "Explain this diff")).toBe("")
    expect(unsentAfterSending("Explain this diff and", "Explain this diff")).toBe(" and")
    expect(unsentAfterSending("Explain that", "Explain this diff")).toBe("Explain that")
    expect(unsentAfterSending("", "Explain this diff")).toBe("")
  })
})
