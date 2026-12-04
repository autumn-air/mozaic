import { describe, expect, it } from "vitest"
import type { BylinePart } from "../src/generated/mozaic_ui.ts"
import { keyed } from "../src/renderer/byline.ts"

describe("a headline's byline", () => {
  it("keys each part by what it says, counting repeats", () => {
    const parts: BylinePart[] = [
      { _tag: "person", value: "Grace Hopper" },
      { _tag: "code", value: "main" },
      { _tag: "text", value: "into" },
      { _tag: "code", value: "main" },
      { _tag: "badge", text: "Draft", tone: null, color: "purple" },
    ]
    expect(keyed(parts).map(({ key }) => key)).toEqual([
      "person:Grace Hopper:0",
      "code:main:0",
      "text:into:0",
      "code:main:1",
      "badge:Draft:0",
    ])
  })
})
