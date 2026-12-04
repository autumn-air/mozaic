import { describe, expect, it } from "vitest"
import { numbered } from "../src/renderer/naming.ts"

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
})
