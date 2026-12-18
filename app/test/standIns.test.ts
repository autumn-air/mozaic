import { describe, expect, it } from "vitest"
import { type StandIns, standInSelectionActions } from "../src/renderer/standIns.ts"

const ports: StandIns = {
  path: "/s/ports.sketch.json",
  title: "Port chips · Prototype",
  palette: [],
  selection: [
    { label: "Explain port", detail: "says what listens", value: null },
    { label: "Stop port", detail: null, value: null },
  ],
  settings: [],
}

describe("a prototype's right-click actions", () => {
  it("are offered for anything you right-click, in a submenu named Prototype, marked as stand-ins", () => {
    const actions = standInSelectionActions([ports])
    expect(actions.map(({ value }) => value.label)).toEqual(["Explain port", "Stop port"])
    const first = actions[0]
    expect(first?.pkg).toBe("mozaic:sketch")
    expect(first?.value.group).toBe("Prototype")
    expect(first?.value.bare).toBe(true)
    expect(first?.value.description).toBe("Prototype · says what listens")
    expect(actions[1]?.value.description).toBe("Prototype · Port chips · Prototype")
    expect(first?.value.request).toBe("stand-in-action")
  })

  it("are none when no prototype lists any", () => {
    expect(standInSelectionActions([])).toEqual([])
    expect(standInSelectionActions([{ ...ports, selection: [] }])).toEqual([])
  })
})
