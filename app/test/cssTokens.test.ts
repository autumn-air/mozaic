import { describe, expect, it } from "vitest"
import { judge, rawValues } from "../../scripts/cssTokens.ts"

const found = (css: string) => rawValues(css).map(({ property, value }) => `${property}: ${value}`)

describe("which style values are raw", () => {
  it("refuses pixels for spacing, radius, shadow, and font size", () => {
    expect(found(".a { padding: 4px 8px; margin-top: 3px; gap: 6px; border-radius: 8px; font-size: 13px }")).toEqual([
      "padding: 4px 8px",
      "margin-top: 3px",
      "gap: 6px",
      "border-radius: 8px",
      "font-size: 13px",
    ])
    expect(found(".a { box-shadow: 0 8px 24px rgb(0 0 0 / 30%) }")).toHaveLength(1)
    expect(found(".a { border-top-left-radius: 4px; row-gap: 2px }")).toHaveLength(2)
  })

  it("refuses pixels in a font shorthand but not a role", () => {
    expect(found(".a { font: 600 11.5px var(--font-ui) }")).toEqual(["font: 600 11.5px var(--font-ui)"])
    expect(found(".a { font: 12px / 16px var(--font-mono) }")).toHaveLength(1)
    expect(
      found(".a { font: var(--role-label); font: inherit; font-weight: 600; font-family: var(--font-ui) }"),
    ).toEqual([])
    expect(found(".a { font: 700 calc(var(--size) * 0.42) / 1 var(--font-ui) }")).toEqual([])
  })

  it("refuses a number for z-index but not a layer", () => {
    expect(found(".a { z-index: 10 }")).toEqual(["z-index: 10"])
    expect(found(".a { z-index: calc(var(--layer) * 100) }")).toHaveLength(1)
    expect(found(".a { z-index: var(--layer-menu) }")).toEqual([])
    expect(found(".a { z-index: 0 }")).toEqual([])
  })

  it("accepts tokens, zero, percentages, and what they are used in", () => {
    expect(
      found(
        ".a { padding: 0 var(--space-2); margin: calc(var(--space-2) * -1) auto; gap: 0; border-radius: 50%; width: 12px }",
      ),
    ).toEqual([])
    expect(found(".a { padding: var(--space-2, 8px) }")).toEqual([])
  })

  it("ignores comments and other properties", () => {
    expect(
      found("/* padding: 4px */ .a { grid-gap: 4px; margin-inline-start: 0; padding-left: var(--space-1) }"),
    ).toEqual([])
  })

  it("reports the line", () => {
    expect(rawValues(".a {\n  color: red;\n  gap: 6px;\n}")).toMatchObject([{ line: 3 }])
  })
})

describe("what the check refuses", () => {
  const kit = new Map([["kit/a.css", rawValues(".a { gap: 6px }")]])
  const clean = new Map([["kit/a.css", []]])

  it("refuses a raw value in a kit file, naming where", () => {
    expect(judge(kit, new Map(), {}).refused).toEqual(["kit/a.css:1: gap: 6px (use a token)"])
  })

  it("refuses base.css growing past its count", () => {
    expect(judge(clean, new Map([["base.css", 11]]), { "base.css": 10 }).refused).toHaveLength(1)
  })

  it("lets base.css hold its count, and says when it falls", () => {
    expect(judge(clean, new Map([["base.css", 10]]), { "base.css": 10 })).toEqual({ refused: [], lowered: [] })
    expect(judge(clean, new Map([["base.css", 8]]), { "base.css": 10 })).toEqual({
      refused: [],
      lowered: ["base.css: 10 to 8"],
    })
  })
})
