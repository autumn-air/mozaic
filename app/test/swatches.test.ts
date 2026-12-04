import { describe, expect, it } from "vitest"
import { assigned, SWATCHES } from "../src/renderer/swatches.ts"

describe("workspace and group colors", () => {
  it("keep a swatch you chose and hand the rest the least used, in the theme's order", () => {
    const colors = assigned(
      [
        { key: "a", color: "blue" },
        { key: "b", color: "" },
        { key: "c", color: "peach" },
      ],
      ["red", "blue", "green"],
    )
    expect([...colors]).toEqual([
      ["a", "blue"],
      ["b", "red"],
      ["c", "green"],
    ])
  })

  it("leave out the color to avoid, unless it's the only one", () => {
    expect(assigned([{ key: "g", color: "" }], ["red", "blue"], "red").get("g")).toBe("blue")
    expect(assigned([{ key: "g", color: "" }], ["red"], "red").get("g")).toBe("red")
    expect(assigned([{ key: "g", color: "" }], []).size).toBe(0)
  })

  it("start from every palette color from red to pink", () => {
    expect(SWATCHES[0]).toBe("red")
    expect(SWATCHES.at(-1)).toBe("pink")
  })
})
