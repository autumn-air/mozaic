import { describe, expect, it, vi } from "vitest"
import { type ButtonMenu, buttonMenu } from "../src/renderer/railMenu.ts"
import type { MenuAction, MenuChoice } from "../src/renderer/textMenu.ts"

const arrange: MenuAction = { label: "Rail buttons…", run: () => {} }

const menu = (over: Partial<ButtonMenu> = {}): ButtonMenu => ({
  side: "right",
  position: { index: 1, count: 3 },
  docked: false,
  opening: "sidebar",
  move: () => {},
  moveTo: () => {},
  hide: () => {},
  openAs: () => {},
  putBack: () => {},
  arrange,
  ...over,
})

const labels = (choices: readonly MenuChoice[]) => choices.map((choice) => choice.label)

const group = (choices: readonly MenuChoice[], label: string) => {
  const found = choices.find((choice) => choice.label === label)
  if (!found || !("choices" in found)) throw new Error(`no ${label} submenu`)
  return found.choices
}

describe("a rail button's menu", () => {
  it("moves along the rail, then Rail, Open as, and Rail buttons… last", () => {
    expect(labels(buttonMenu(menu()))).toEqual(["Move up", "Move down", "Rail", "Open as", "Rail buttons…"])
    expect(labels(buttonMenu(menu({ side: "top", position: { index: 0, count: 2 } })))).toEqual([
      "Move right",
      "Rail",
      "Open as",
      "Rail buttons…",
    ])
  })

  it("marks the current rail and hides from inside Rail", () => {
    const rail = group(buttonMenu(menu({ side: "top" })), "Rail")
    expect(rail.map((choice) => [choice.label, choice.current])).toEqual([
      ["Left rail", false],
      ["Top rail", true],
      ["Right rail", false],
      ["Hide from rail", undefined],
    ])
  })

  it("moves to another rail and does nothing for the current one", () => {
    const moveTo = vi.fn()
    const rail = group(buttonMenu(menu({ moveTo })), "Rail")
    rail[0]?.run()
    rail[2]?.run()
    expect(moveTo).toHaveBeenCalledTimes(1)
    expect(moveTo).toHaveBeenCalledWith("left")
  })

  it("marks how it opens and opens that way when picked, even the current one", () => {
    const openAs = vi.fn()
    const opens = group(buttonMenu(menu({ openAs, opening: "panel" })), "Open as")
    expect(opens.map((choice) => [choice.label, choice.current])).toEqual([
      ["Sidebar", false],
      ["Panel", true],
      ["Dialog", false],
      ["Popover", false],
    ])
    for (const choice of opens) choice.run()
    expect(openAs.mock.calls).toEqual([["sidebar"], ["panel"], ["dialog"], ["popover"]])
  })

  it("offers Put back on the canvas for a docked panel instead of Open as", () => {
    expect(labels(buttonMenu(menu({ docked: true, opening: null })))).toEqual([
      "Move up",
      "Move down",
      "Rail",
      "Put back on the canvas",
      "Rail buttons…",
    ])
    expect(labels(buttonMenu(menu({ opening: null })))).not.toContain("Open as")
  })
})
