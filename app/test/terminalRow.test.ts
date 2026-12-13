import { describe, expect, it } from "vitest"
import type { Item, Placing } from "../src/generated/mozaic_ui.ts"
import { isShown } from "../src/renderer/lingering.ts"
import { headingsOf } from "../src/renderer/terminalRow.ts"

const row = (text: string, section: string | null) => {
  const placing: Placing = { quiet: null, section, inline: false, hover: null }
  const item: Item = { text, detail: null, tone: null, menu: [], more: null, placing, popover: null }
  return { pkg: "mozaic:terminal", item }
}

describe("an item in the terminal's row", () => {
  it("shows unless its placing keeps it to the menu", () => {
    expect(isShown(null, 0, 99_000)).toBe(true)
    expect(isShown(undefined, 0, 99_000)).toBe(true)
    expect(isShown({ _tag: "menuOnly" }, 0, 0)).toBe(false)
  })

  it("lingers for its seconds from when it first appeared, then leaves the row", () => {
    const quiet = { _tag: "afterSeconds", value: 10 } as const
    expect(isShown(quiet, 1_000, 1_000)).toBe(true)
    expect(isShown(quiet, 1_000, 10_999)).toBe(true)
    expect(isShown(quiet, 1_000, 11_000)).toBe(false)
  })
})

describe("the terminal's menu", () => {
  it("heads each run of items with one heading, naming it once", () => {
    const rows = [row("⎇ main", "Branch"), row("● python3", "Servers"), row("● vite", "Servers"), row("Other", null)]
    expect(headingsOf(rows)).toEqual(["Branch", "Servers", null, null])
  })
})
