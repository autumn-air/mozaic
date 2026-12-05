import { describe, expect, it } from "vitest"
import { dockChoice } from "../src/renderer/dockMenu.ts"

describe("a panel's Dock in submenu", () => {
  it("offers each sidebar and docks the panel in the one picked", () => {
    const docked: string[] = []
    const choice = dockChoice((side) => docked.push(side))
    expect(choice.label).toBe("Dock in")
    if (!("choices" in choice)) throw new Error("Dock in should be a submenu")
    expect(choice.choices.map(({ label }) => label)).toEqual(["Left sidebar", "Right sidebar"])
    for (const each of choice.choices) if ("run" in each) each.run()
    expect(docked).toEqual(["left", "right"])
  })
})
