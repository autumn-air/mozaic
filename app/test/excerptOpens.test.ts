import { describe, expect, it } from "vitest"
import { excerptOpening } from "../src/renderer/excerptOpens.ts"

describe("how a new excerpt opens", () => {
  it("opens the whole file when nothing is set", () => {
    expect(excerptOpening(undefined, "/a.ts", 12)).toEqual({ path: "/a.ts", line: 12, whole: true })
  })

  it("opens the whole file when the setting says so", () => {
    expect(excerptOpening({ codeFromClaude: "theWholeFile" }, "/a.ts", 12).whole).toBe(true)
  })

  it("opens just the excerpt when the setting says so", () => {
    expect(excerptOpening({ codeFromClaude: "justTheExcerpt" }, "/a.ts", 12)).toEqual({
      path: "/a.ts",
      line: 12,
      whole: false,
    })
  })

  it("opens the whole file for a value it does not know", () => {
    expect(excerptOpening({ codeFromClaude: "something-else" }, "/a.ts", 12).whole).toBe(true)
  })
})
