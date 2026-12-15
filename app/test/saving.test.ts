import { describe, expect, it } from "vitest"
import { autoSaveDue, draftAfterSave } from "../src/renderer/saving.ts"

describe("saving by itself", () => {
  it("is due only while it's on, there are edits, and nothing holds it back", () => {
    expect(autoSaveDue(true, "edited", false)).toBe(true)
    expect(autoSaveDue(false, "edited", false)).toBe(false)
    expect(autoSaveDue(true, undefined, false)).toBe(false)
    expect(autoSaveDue(true, "edited", true)).toBe(false)
  })

  it("keeps what was typed while a save was on its way", () => {
    expect(draftAfterSave("saved", "saved")).toBeUndefined()
    expect(draftAfterSave("saved and more", "saved")).toBe("saved and more")
    expect(draftAfterSave(undefined, "saved")).toBeUndefined()
  })
})
