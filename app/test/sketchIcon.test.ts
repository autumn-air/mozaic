import { describe, expect, it } from "vitest"
import { rememberedIcon } from "../src/renderer/sketchIcon.ts"

describe("a docked sketch's icon", () => {
  it("is the icon the prototype's file named, kept as JSON text", () => {
    expect(
      rememberedIcon([
        { key: "pick", value: '"a"' },
        { key: "#icon", value: '"ports"' },
      ]),
    ).toBe("ports")
  })

  it("is nothing when none was kept, or what was kept is not a name", () => {
    expect(rememberedIcon([])).toBeUndefined()
    expect(rememberedIcon([{ key: "#icon", value: "3" }])).toBeUndefined()
    expect(rememberedIcon([{ key: "#icon", value: "not json" }])).toBeUndefined()
    expect(rememberedIcon([{ key: "#icon", value: '""' }])).toBeUndefined()
  })
})
