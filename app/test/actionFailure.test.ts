import { describe, expect, it, vi } from "vitest"
import type { Block } from "../src/generated/mozaic_ui.ts"
import { buttonLabels, failureAfter } from "../src/renderer/actionFailure.ts"

const retry = vi.fn()

describe("what a failed action leaves", () => {
  it("keeps the failure with its label and a way to run it again", () => {
    expect(failureAfter(undefined, "Make PR", "boom", retry)).toEqual({ label: "Make PR", text: "boom", retry })
  })

  it("clears when the same action works", () => {
    const before = { label: "Make PR", text: "boom", retry }
    expect(failureAfter(before, "Make PR", undefined, retry)).toBeUndefined()
  })

  it("stays when another action works", () => {
    const before = { label: "Make PR", text: "boom", retry }
    expect(failureAfter(before, "Refresh", undefined, retry)).toBe(before)
  })

  it("is replaced by a newer failure", () => {
    const before = { label: "Make PR", text: "boom", retry }
    expect(failureAfter(before, "Refresh", "bang", retry)?.label).toBe("Refresh")
  })
})

describe("the buttons a page draws", () => {
  it("are the labels of its action, back and primary blocks", () => {
    const action = { request: "r", payload: "{}", strm: null, confirm: null, emphasis: null, icon: null, hint: null }
    const blocks = [
      { _tag: "primary", label: "Go", ...action },
      { _tag: "action", label: "Stop", ...action },
      { _tag: "heading", value: "Hi" },
    ] as unknown as readonly Block[]
    expect([...buttonLabels(blocks)]).toEqual(["Go", "Stop"])
  })
})
