import { describe, expect, it } from "vitest"
import { familiesOf, fontFace, fontGroups, MONOSPACE, OTHER_FONTS } from "../src/renderer/fonts.ts"

const MONO = new Set(["Menlo", "JetBrains Mono"])

const measure = (family: string, text: string) => (MONO.has(family) ? text.length * 8 : text.includes("W") ? 60 : 20)

describe("the fonts a font setting offers", () => {
  it("name each family once, in order, from the faces this Mac has", () => {
    expect(
      familiesOf([{ family: "Menlo" }, { family: "Avenir" }, { family: "Menlo" }, { family: "JetBrains Mono" }]),
    ).toEqual(["Avenir", "JetBrains Mono", "Menlo"])
  })

  it("list the monospace ones first, found by letters of one width, then the others", () => {
    expect(fontGroups(["Avenir", "JetBrains Mono", "Menlo"], measure)).toEqual([
      { family: "JetBrains Mono", group: MONOSPACE },
      { family: "Menlo", group: MONOSPACE },
      { family: "Avenir", group: OTHER_FONTS },
    ])
  })

  it("draw each name in its own face, quoted so any name reads, falling back to the window's", () => {
    expect(fontFace("3270 Nerd Font")).toBe('"3270 Nerd Font", var(--font-ui)')
  })
})
