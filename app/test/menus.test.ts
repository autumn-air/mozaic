import { describe, expect, it } from "vitest"
import { steppedItem } from "../src/renderer/menuKeys.ts"
import { aimsAt } from "../src/renderer/submenus.ts"
import {
  choiceItems,
  filledDescription,
  grouped,
  type Item,
  iconed,
  type MenuChoice,
  opensMenu,
  step,
  textMenuItems,
  visibleEdges,
  wantsTarget,
} from "../src/renderer/textMenu.ts"

type Shape = { editable?: boolean; selected?: boolean; choices?: readonly MenuChoice[] }

const menu = ({ editable = false, selected = false, choices = [] }: Shape) =>
  textMenuItems({ editable, selected, choices })

const shown = (items: readonly Item[]): unknown[] =>
  items.map((item) => {
    if (item.kind === "edit") return [item.label, item.enabled]
    if (item.kind === "separator") return ["—"]
    if (item.kind === "submenu") return [item.label, shown(item.items)]
    return [item.label]
  })

const run = () => {}

describe("the text menu", () => {
  it("offers cut, copy and paste only when they can work", () => {
    expect(shown(menu({ selected: true }))).toEqual([
      ["Cut", false],
      ["Copy", true],
      ["Paste", false],
      ["—"],
      ["Select All", true],
    ])
    expect(shown(menu({ editable: true, selected: true })).slice(0, 3)).toEqual([
      ["Cut", true],
      ["Copy", true],
      ["Paste", true],
    ])
  })

  it("lists what extensions offer for the selection after a line, each group as a submenu", () => {
    const choices = [
      { label: "Look it up", run },
      { label: "Agent", choices: [{ label: "Prompt…", run }] },
    ]
    expect(shown(menu({ selected: true, choices }).slice(-3))).toEqual([
      ["—"],
      ["Look it up"],
      ["Agent", [["Prompt…"]]],
    ])
  })

  it("leaves the line out when nothing is offered", () => {
    const items = menu({ selected: true })
    expect(items.some((item) => item.kind === "action" || (item.kind === "separator" && item.name === "actions"))).toBe(
      false,
    )
  })

  it("moves through the items that can be used, wrapping around, stopping on a submenu", () => {
    const items = menu({ selected: true })
    expect(step(items, null, 1)).toBe(1)
    expect(step(items, 1, 1)).toBe(4)
    expect(step(items, 4, 1)).toBe(1)
    expect(step(items, null, -1)).toBe(4)
    expect(step(items, 1, -1)).toBe(4)
    const offered = menu({ selected: true, choices: [{ label: "Agent", choices: [{ label: "Prompt…", run }] }] })
    expect(step(offered, 4, 1)).toBe(6)
    const moves: readonly Item[] = [
      { kind: "action", label: "Back", run, enabled: false },
      { kind: "action", label: "Reload", run },
    ]
    expect(step(moves, null, 1)).toBe(1)
    expect(step(moves, 1, 1)).toBe(1)
  })

  it("keeps to the part of the window the screen shows, above the Dock", () => {
    const window = { innerWidth: 1400, innerHeight: 950, outerHeight: 950, screenX: 50, screenY: 32 }
    const screen = { left: 0, top: 32, width: 1512, height: 900 }
    expect(visibleEdges({ ...window, available: screen })).toEqual({ right: 1400, bottom: 900 })
    expect(visibleEdges({ ...window, innerHeight: 800, outerHeight: 800, available: screen })).toEqual({
      right: 1400,
      bottom: 800,
    })
    expect(visibleEdges({ ...window, screenX: 1512 + 100, available: { ...screen, left: 1512 } })).toEqual({
      right: 1400,
      bottom: 900,
    })
    expect(visibleEdges({ ...window, screenX: 200, available: screen })).toEqual({ right: 1312, bottom: 900 })
  })
})

describe("what extensions offer", () => {
  it("keeps ungrouped actions first, then a submenu for each group in the order it first came", () => {
    const action = (label: string, group: string | null) => ({ label, group, run })
    const offered = grouped([
      action("Copy as context", "Agent"),
      action("Look it up", null),
      action("Share…", "Share"),
      action("Change it with your agent…", "Agent"),
      action("Translate", null),
    ])
    expect(
      offered.map((choice) =>
        "choices" in choice ? [choice.label, choice.choices.map(({ label }) => label)] : choice.label,
      ),
    ).toEqual([
      "Look it up",
      "Translate",
      ["Agent", ["Copy as context", "Change it with your agent…"]],
      ["Share", ["Share…"]],
    ])
  })

  it("keeps each action's icon and description, and heads every group with what you right-clicked", () => {
    const heading = { name: "config.rs", detail: "lines 2–4" }
    const prompt = { label: "Prompt…", group: "Agent", run, icon: "explain", description: "Ask {target} about this" }
    const [agent] = grouped([prompt], heading)
    expect(agent).toEqual({
      label: "Agent",
      heading,
      choices: [{ label: "Prompt…", run, icon: "explain", description: "Ask {target} about this" }],
    })
    const [submenu] = choiceItems(agent === undefined ? [] : [agent])
    expect(submenu).toMatchObject({ kind: "submenu", heading, items: [{ kind: "action", icon: "explain" }] })
  })

  it("draws an icon column only for a menu with an icon in it", () => {
    expect(
      iconed([
        { label: "Copy as context", run, icon: "copy" },
        { label: "Prompt…", run },
      ]),
    ).toBe(true)
    expect(
      iconed([
        { label: "Copy", run },
        { kind: "separator", name: "all" },
      ]),
    ).toBe(false)
  })

  it("names the target in a description that asks for it, as many times as it does", () => {
    expect(wantsTarget("Ask {target} about this")).toBe(true)
    expect(wantsTarget("Report it, or have Claude change it")).toBe(false)
    expect(filledDescription("Ask {target}, then {target} again", "Claude in api")).toBe(
      "Ask Claude in api, then Claude in api again",
    )
  })
})

describe("a submenu", () => {
  const box = { left: 300, right: 460, top: 100, bottom: 220 }

  it("stays open while the pointer heads into it, even across the items between", () => {
    expect(aimsAt({ x: 250, y: 140 }, { x: 270, y: 150 }, box)).toBe(true)
    expect(aimsAt({ x: 250, y: 140 }, { x: 270, y: 120 }, box)).toBe(true)
    expect(aimsAt({ x: 250, y: 140 }, { x: 255, y: 175 }, box)).toBe(false)
    expect(aimsAt({ x: 250, y: 140 }, { x: 240, y: 145 }, box)).toBe(false)
    expect(aimsAt({ x: 250, y: 140 }, { x: 250, y: 160 }, box)).toBe(false)
  })

  it("aims the other way when it opened to the left", () => {
    const left = { left: 40, right: 200, top: 100, bottom: 220 }
    expect(aimsAt({ x: 250, y: 140 }, { x: 230, y: 150 }, left)).toBe(true)
    expect(aimsAt({ x: 250, y: 140 }, { x: 270, y: 150 }, left)).toBe(false)
  })
})

describe("a menu's keys", () => {
  it("open the right-click menu with ⇧F10 or the menu key, and nothing else", () => {
    const key = (key: string, more: Partial<{ shiftKey: boolean; metaKey: boolean }> = {}) => ({
      key,
      shiftKey: false,
      metaKey: false,
      altKey: false,
      ctrlKey: false,
      ...more,
    })
    expect(opensMenu(key("F10", { shiftKey: true }))).toBe(true)
    expect(opensMenu(key("ContextMenu"))).toBe(true)
    expect(opensMenu(key("F10"))).toBe(false)
    expect(opensMenu(key("F10", { shiftKey: true, metaKey: true }))).toBe(false)
  })

  it("move down and up around the ends, and Home and End go to the first and last", () => {
    expect(steppedItem("ArrowDown", -1, 3)).toBe(0)
    expect(steppedItem("ArrowDown", 2, 3)).toBe(0)
    expect(steppedItem("ArrowUp", 0, 3)).toBe(2)
    expect(steppedItem("Home", 1, 3)).toBe(0)
    expect(steppedItem("End", 0, 3)).toBe(2)
    expect(steppedItem("a", 0, 3)).toBeNull()
    expect(steppedItem("ArrowDown", -1, 0)).toBeNull()
  })
})
