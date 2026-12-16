import { describe, expect, it } from "vitest"
import type { Entry, Sent } from "../src/generated/mozaic_ui.ts"
import { panelMenuChoices } from "../src/renderer/panelMenu.ts"
import type { MenuAction, MenuGroup } from "../src/renderer/textMenu.ts"

const color = (label: string, current: boolean) => ({
  label,
  description: null,
  current,
  sent: { request: "set-color", payload: JSON.stringify({ color: label.toLowerCase() }) },
  swatch: label.toLowerCase(),
})

const entries: readonly Entry[] = [
  {
    label: "Color",
    description: "Yellow",
    current: false,
    does: { _tag: "submenu", value: [color("Yellow", true), color("Green", false)] },
    fold: null,
    shortcut: null,
  },
  {
    label: "Clear",
    description: null,
    current: false,
    does: { _tag: "request", request: "clear", payload: "{}" },
    fold: null,
    shortcut: null,
  },
  { label: "Notes", description: null, current: false, does: { _tag: "heading" }, fold: null, shortcut: null },
]

describe("a panel kind's own menu entries", () => {
  it("turn a submenu into a group whose picks send their requests, marking the current one", () => {
    const sent: Sent[] = []
    const [group] = panelMenuChoices(entries, (each) => sent.push(each)) as [MenuGroup]
    expect(group.label).toBe("Color")
    expect(group.choices.map(({ label, current, swatch }) => [label, current, swatch])).toEqual([
      ["Yellow", true, "yellow"],
      ["Green", false, "green"],
    ])
    group.choices[1]?.run()
    expect(sent).toEqual([{ request: "set-color", payload: '{"color":"green"}' }])
  })

  it("turn a request into an item and leave out what a panel menu can't do", () => {
    const sent: Sent[] = []
    const choices = panelMenuChoices(entries, (each) => sent.push(each))
    expect(choices.map(({ label }) => label)).toEqual(["Color", "Clear"])
    ;(choices[1] as MenuAction).run()
    expect(sent).toEqual([{ request: "clear", payload: "{}" }])
  })
})
