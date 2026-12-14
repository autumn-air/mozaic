import { describe, expect, it } from "vitest"
import { colorChoices } from "../src/renderer/colorRow.ts"
import type { MenuAction } from "../src/renderer/textMenu.ts"

const run = () => {}
const pick = (label: string, swatch?: string | null): MenuAction => ({ label, run, current: label === "Green", swatch })

describe("a menu group drawn as a row of colors", () => {
  it("is one whose every choice has a palette swatch, keeping each label and which is current", () => {
    expect(colorChoices([pick("Yellow", "yellow"), pick("Green", "green")])).toEqual([
      { color: "yellow", label: "Yellow", current: false, run },
      { color: "green", label: "Green", current: true, run },
    ])
  })

  it("stays a list of names when a choice has no swatch or one outside the palette", () => {
    expect(colorChoices([pick("Yellow", "yellow"), pick("Plain")])).toBeNull()
    expect(colorChoices([pick("Yellow", "yellow"), pick("Peach", "peach")])).toBeNull()
    expect(colorChoices([])).toBeNull()
  })
})
