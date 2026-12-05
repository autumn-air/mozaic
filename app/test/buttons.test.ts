import { describe, expect, it } from "vitest"
import type { Block } from "../src/generated/mozaic_ui.ts"
import { buttonRun, SEGMENTS_UP_TO, segmented } from "../src/renderer/buttons.ts"

const button = (_tag: "action" | "primary" | "back", label: string) =>
  ({ _tag, label, request: "x", payload: "{}", strm: null, confirm: null }) as Block
const text = (value: string): Block => ({ _tag: "text", value })

describe("a row of buttons", () => {
  it("takes the action and primary blocks that follow one another", () => {
    const blocks = [
      text("before"),
      button("action", "Pull"),
      button("primary", "Push"),
      button("action", "Fetch"),
      text("after"),
    ]
    expect(buttonRun(blocks, 1)).toBe(3)
    expect(buttonRun(blocks, 2)).toBe(2)
  })

  it("is one block for a lone button, and none for anything else", () => {
    const blocks = [text("before"), button("action", "Pull"), text("after")]
    expect(buttonRun(blocks, 1)).toBe(1)
    expect(buttonRun(blocks, 0)).toBe(0)
  })

  it("leaves a back link out of the row", () => {
    const blocks = [button("back", "Extensions"), button("action", "Pull")]
    expect(buttonRun(blocks, 0)).toBe(0)
    expect(buttonRun(blocks, 1)).toBe(1)
  })
})

describe("a segmented choice", () => {
  it("is drawn for four options or fewer", () => {
    expect(SEGMENTS_UP_TO).toBe(4)
    expect(segmented(2, undefined)).toBe(true)
    expect(segmented(4, undefined)).toBe(true)
    expect(segmented(5, undefined)).toBe(false)
  })

  it("follows an extension's flag when it sets one", () => {
    expect(segmented(6, true)).toBe(true)
    expect(segmented(3, false)).toBe(false)
  })

  it("is never drawn for a lone option or none", () => {
    expect(segmented(1, true)).toBe(false)
    expect(segmented(0, undefined)).toBe(false)
  })
})
