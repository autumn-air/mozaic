import { describe, expect, it } from "vitest"
import { rowClass } from "../src/renderer/rowLayout.ts"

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
})
