import { describe, expect, it } from "vitest"
import { entryRowClass, rowClass } from "../src/renderer/rowLayout.ts"

describe("a listing row's layout", () => {
  it("keeps its buttons beside the title in any listing that is not the Inbox", () => {
    expect(rowClass(2, false)).toBe("flow-row with-actions")
    expect(rowClass(1, false)).toBe("flow-row with-actions")
    expect(rowClass(0, false)).toBe("flow-row")
  })

  it("puts an Inbox row's answers under its title only when it has answers beyond Dismiss", () => {
    expect(rowClass(4, true)).toBe("flow-row with-actions answering")
    expect(rowClass(1, true)).toBe("flow-row with-actions")
  })

  it("puts an Inbox entry's answers in one column under its title, and leaves every other listing's entry alone", () => {
    expect(entryRowClass(false, 3, true)).toBe("listing-row answering")
    expect(entryRowClass(true, 3, true)).toBe("listing-row iconed answering")
    expect(entryRowClass(false, 1, true)).toBe("listing-row")
    expect(entryRowClass(false, 3, false)).toBe("listing-row")
    expect(entryRowClass(true, 0, false)).toBe("listing-row iconed")
  })
})
