import { readFileSync } from "node:fs"
import { describe, expect, it } from "vitest"

const group = readFileSync(new URL("../src/renderer/styles/kit/group.css", import.meta.url), "utf8")

const rule = (selector: string) => {
  const start = group.indexOf(`${selector} {`)
  return start < 0 ? "" : group.slice(start, group.indexOf("}", start))
}

describe("a row group", () => {
  it("wraps its blocks and lets each keep its own width", () => {
    const row = rule('.kit-group[data-arrangement="row"]')
    expect(row).toContain("flex-flow: row wrap")
    const blocks = rule('.kit-group[data-arrangement="row"] > *')
    expect(blocks).toContain("flex: 0 1 auto")
    expect(blocks).not.toContain("--overlay-sm")
  })

  it("still gives a grid its column width", () => {
    expect(rule('.kit-group[data-arrangement="grid"]')).toContain("--overlay-sm")
  })
})
