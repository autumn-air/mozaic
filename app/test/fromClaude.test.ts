import { describe, expect, it } from "vitest"
import { claudeOf, fromClaudeTip } from "../src/renderer/fromClaude.ts"

describe("a command Claude ran in another terminal", () => {
  const claimed = [
    { block: "4", claude: "terminal:a" },
    { block: "9", claude: "terminal:b" },
  ]

  it("names the terminal Claude ran it from, and a command you typed names none", () => {
    expect(claudeOf(claimed, "9")).toBe("terminal:b")
    expect(claudeOf(claimed, "5")).toBeNull()
    expect(claudeOf([], "9")).toBeNull()
  })

  it("says in its hover where Claude ran it from, and how to open that terminal", () => {
    expect(fromClaudeTip("finance-ui")).toBe("Claude ran this command from finance-ui. Click to open it.")
    expect(fromClaudeTip(null)).toBe("Claude ran this command")
  })
})
