import { describe, expect, it } from "vitest"
import { plainLine } from "../src/renderer/plainErrors.ts"

describe("what Files says when it couldn't", () => {
  it("says plainly that nothing was deleted when the Trash refuses, even for a missing file", () => {
    expect(plainLine("couldn't move /r/a to the Trash. Nothing was deleted. The file doesn't exist.")).toBe(
      "Couldn't move it to the Trash. Nothing was deleted",
    )
  })

  it("says plainly that a moved or deleted file wasn't saved", () => {
    expect(plainLine("/r/a.ts was moved or deleted, so it wasn't saved")).toBe(
      "This file was moved or deleted, so it wasn't saved",
    )
  })

  it("keeps a long name or a long refusal whole", () => {
    const taken = `There's already something called ${"long-name-".repeat(8)}.ts there`
    expect(plainLine(taken)).toBe(taken)
    const root = "web is, or holds, a folder of a workspace's Files or your home folder, so it can't be renamed"
    expect(plainLine(root)).toBe(root)
  })
})
