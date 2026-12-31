import { describe, expect, it } from "vitest"
import { autoSaveDue, draftAfterSave, saysGone, saysThereAgain, troubleOnceBack } from "../src/renderer/saving.ts"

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

describe("a file that vanished under a panel", () => {
  it("is told apart from one that came back before it was put back", () => {
    expect(saysGone("/r/a.ts was moved or deleted, so it wasn't saved")).toBe(true)
    expect(saysThereAgain("/r/a.ts is there again, so it wasn't written over")).toBe(true)
    expect(saysGone("/r/a.ts changed on disk since you started editing it")).toBe(false)
  })

  it("stops warning about the file once it comes back unchanged, and keeps other warnings", () => {
    expect(troubleOnceBack("gone")).toBeUndefined()
    expect(troubleOnceBack("conflict")).toBe("conflict")
  })
})
