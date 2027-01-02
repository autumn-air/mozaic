import { describe, expect, it } from "vitest"
import {
  decodeStandIns,
  type StandIns,
  standInOf,
  standInSelectionActions,
  standInTabs,
} from "../src/renderer/standIns.ts"

const ports: StandIns = {
  path: "/s/ports.sketch.json",
  title: "Port chips · Prototype",
  palette: [],
  selection: [
    { label: "Explain port", detail: "says what listens", value: null, kind: null, options: [] },
    { label: "Stop port", detail: null, value: null, kind: null, options: [] },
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

const polling: StandIns = {
  ...ports,
  settings: [{ label: "Poll every", detail: "seconds between checks", value: "5", kind: null, options: [] }],
}

describe("what a prototype stands in for", () => {
  it("is read when the extension leaves out what an entry doesn't have", () => {
    const written = { ...ports, selection: [{ label: "Stop port", options: [] }] }
    expect(decodeStandIns(JSON.stringify([written]))).toEqual([{ ...ports, selection: ports.selection.slice(1) }])
  })
})

describe("a prototype's settings", () => {
  it("are one tab named for the prototype, after the real ones, only for a prototype that lists some", () => {
    const tabs = standInTabs([ports, polling])
    expect(tabs.map(({ title }) => title)).toEqual(["Port chips · Prototype"])
    expect(tabs[0]?.pkgs).toEqual(["prototype:/s/ports.sketch.json"])
    expect(standInTabs([ports])).toEqual([])
  })

  it("are found again from the tab that shows them", () => {
    const [tab] = standInTabs([polling])
    expect(standInOf(tab, [polling])?.settings[0]?.label).toBe("Poll every")
    expect(standInOf({ title: "Files", order: 1, pkgs: ["mozaic:file"] }, [polling])).toBeUndefined()
    expect(standInOf(undefined, [polling])).toBeUndefined()
  })
})
