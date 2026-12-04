import { describe, expect, it } from "vitest"
import { inEffect, offeredPresets, presetsOf } from "../src/renderer/presets.ts"

const offered = (pkg: string, id: string, yours = false) => ({
  pkg,
  table: JSON.stringify({
    id,
    name: id,
    description: null,
    yours,
    settings: [{ key: ["density"], value: '"compact"' }],
  }),
})

describe("presets", () => {
  it("come from each extension and from you, leaving out one that doesn't decode", () => {
    const presets = offeredPresets([
      offered("mozaic:terminal", "quiet"),
      offered("mozaic:terminal", "yours/focus", true),
      offered("mozaic:agent", "terse"),
      { pkg: "mozaic:broken", table: "{}" },
    ])
    expect(presetsOf(presets, "mozaic:terminal").map(({ id, yours }) => [id, yours])).toEqual([
      ["quiet", false],
      ["yours/focus", true],
    ])
  })
})

describe("a preset in effect", () => {
  it("is one whose every value is what's set now, nested ones included", () => {
    const preset = {
      id: "quiet",
      name: "Quiet",
      description: null,
      yours: false,
      settings: [
        { key: ["density"], value: '"compact"' },
        { key: ["chapters", "show"], value: "false" },
      ],
    }
    expect(inEffect(preset, { density: "compact", chapters: { show: false }, keepOpen: 3 })).toBe(true)
    expect(inEffect(preset, { density: "compact", chapters: { show: true } })).toBe(false)
    expect(inEffect({ ...preset, settings: [] }, {})).toBe(false)
  })
})
