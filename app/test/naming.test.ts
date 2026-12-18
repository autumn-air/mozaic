import { describe, expect, it } from "vitest"
import { numbered, shownName } from "../src/renderer/naming.ts"

describe("panel names", () => {
  it("number a name that's taken, in the order the panels came", () => {
    const names = numbered([
      ["terminal:1", "home"],
      ["file:1", "README.md"],
      ["terminal:2", "home"],
      ["web:1", null],
      ["terminal:3", "home"],
    ])
    expect([...names.values()]).toEqual(["home", "README.md", "home 2", null, "home 3"])
  })

  it("show your own name first, then the title of the Claude in the terminal, then its folder", () => {
    expect(shownName("Lakes board", "Fix login redirect", "mozaic")).toBe("Lakes board")
    expect(shownName(undefined, "Fix login redirect", "mozaic")).toBe("Fix login redirect")
    expect(shownName(undefined, null, "mozaic")).toBe("mozaic")
    expect(shownName(undefined, null, null)).toBeNull()
  })

  it("number two terminals whose Claudes took the same title", () => {
    const names = numbered([
      ["terminal:1", shownName(undefined, "Fix login redirect", "mozaic")],
      ["terminal:2", shownName(undefined, "Fix login redirect", "mozaic")],
      ["terminal:3", shownName(undefined, null, "mozaic")],
    ])
    expect([...names.values()]).toEqual(["Fix login redirect", "Fix login redirect 2", "mozaic"])
  })
})
