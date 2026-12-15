import { describe, expect, it } from "vitest"
import type { WantedPanel } from "../src/renderer/panels.ts"
import { besideFocused } from "../src/renderer/showMePlace.ts"

const wanted = (key: string | null, beside: string | null): WantedPanel => ({
  kind: "sketch",
  args: "{}",
  key,
  beside,
  line: null,
  second: false,
  claude: true,
})

const answer = "/home/you/.config/mozaic/show-me/mozaic-git/search.sketch.json"

describe("where a Show me answer opens", () => {
  it("is beside the focused panel, brought into view, not Claude's own", () => {
    const placed = besideFocused(wanted(answer, "app:extensions"), ["term", "app:extensions"], "term")
    expect(placed.beside).toBe("term")
    expect(placed.nearby).toBe(true)
    expect(placed.claude).toBe(false)
  })

  it("keeps where it opens today when nothing is focused, and still comes into view", () => {
    const placed = besideFocused(wanted(answer, "app:extensions"), ["term"], null)
    expect(placed.beside).toBe("app:extensions")
    expect(placed.nearby).toBe(true)
  })

  it("ignores a focused panel that is in another workspace", () => {
    expect(besideFocused(wanted(answer, "x"), ["term"], "elsewhere").beside).toBe("x")
  })

  it("leaves every other panel as it was", () => {
    const other = wanted("/tmp/a.sketch.json", "term")
    expect(besideFocused(other, ["term", "b"], "b")).toBe(other)
  })
})
