import { describe, expect, it } from "vitest"
import { searched } from "../src/renderer/search.ts"

describe("searching a terminal", () => {
  it("matches every word anywhere in a command or prompt, ignoring case, and nothing to search is no answer", () => {
    expect(searched("git push", ["git commit && git push", "/repo"])).toBe(true)
    expect(searched("PUSH", ["git push"])).toBe(true)
    expect(searched("deploy", ["git push"])).toBe(false)
    expect(searched("  ", ["git push"])).toBeNull()
  })
})
