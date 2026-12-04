import { describe, expect, it } from "vitest"
import { tailFrom } from "../src/renderer/streaming.ts"

describe("text still being written", () => {
  const pieces = [
    { offset: 0, text: "Let " },
    { offset: 4, text: "me " },
    { offset: 7, text: "look" },
    { offset: 11, text: "." },
  ]

  it("adds only what the text doesn't hold yet", () => {
    expect(tailFrom(7, pieces)).toBe("look.")
    expect(tailFrom(7, [{ offset: 4, text: "me lo" }])).toBe("lo")
    expect(tailFrom(12, pieces)).toBe("")
  })

  it("stops at a gap rather than run text together", () => {
    expect(
      tailFrom(7, [
        { offset: 11, text: "." },
        { offset: 7, text: "lo" },
      ]),
    ).toBe("lo")
  })
})
