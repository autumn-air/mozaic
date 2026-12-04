import { describe, expect, it } from "vitest"
import type { BoardCard, BoardColumn } from "../src/generated/mozaic_ui.ts"
import { counted, initials, moved, personColor, staysPut } from "../src/renderer/board.ts"
import { kept, ofCard } from "../src/renderer/filtering.ts"
import { SWATCHES } from "../src/renderer/swatches.ts"

const card = (key: string, title: string, tags: readonly string[] = [], people: readonly string[] = []): BoardCard => ({
  key,
  title,
  kind: `Story ${key}`,
  color: "blue",
  people,
  badges: [],
  links: [],
  actions: [],
  current: false,
  popup: null,
  open: null,
  menu: [],
  tags,
})

const column = (cards: readonly BoardCard[], total: number | null = null): BoardColumn => ({
  key: "doing",
  title: "doing",
  cards,
  total,
  empty: null,
})

describe("a board", () => {
  it("draws a person as the first letters of their first two names", () => {
    expect(initials("Autumn Rockwell")).toBe("AR")
    expect(initials("Grace  Hopper Jr")).toBe("GH")
    expect(initials("renovate")).toBe("R")
    expect(initials("[ACME]\\Reviewer Group")).toBe("AG")
    expect(initials("")).toBe("")
  })

  it("gives a person the same palette color every time", () => {
    expect(personColor("Grace Hopper")).toBe(personColor("Grace Hopper"))
    expect(SWATCHES).toContain(personColor("Ada Lovelace"))
  })

  it("counts a column's cards, and how many it holds when it shows fewer", () => {
    expect(counted(column([card("1", "a"), card("2", "b")]))).toBe("2")
    expect(counted(column([card("1", "a")], 53))).toBe("1 of 53")
    expect(counted(column([card("1", "a")], 1))).toBe("1")
  })

  it("asks to move a card with its key, the column, and the card it now sits above", () => {
    expect(JSON.parse(moved("1201", "merging", "1202"))).toEqual({
      card: "1201",
      column: "merging",
      before: "1202",
    })
    expect(JSON.parse(moved("1201", "done", null))).toEqual({ card: "1201", column: "done", before: null })
  })

  it("sends nothing when a card is dropped where it already was", () => {
    const doing = column([card("1", "a"), card("2", "b"), card("3", "c")])
    expect(staysPut(doing, "2", "3")).toBe(true)
    expect(staysPut(doing, "3", null)).toBe(true)
    expect(staysPut(doing, "1", "3")).toBe(false)
    expect(staysPut(doing, "3", "1")).toBe(false)
    expect(staysPut(doing, "9", null)).toBe(false)
  })

  it("lets a filter keep cards by title, kind, person, or chip", () => {
    const cards = [
      card("1201", "Show the export page", ["mine"], ["Autumn Rockwell"]),
      card("1202", "Change Owner opens a form", ["bug"], ["Grace Hopper"]),
    ]
    const keys = (text: string, tag: string | null) =>
      cards.filter((each) => kept({ text, tag })(ofCard(each))).map(({ key }) => key)
    expect(keys("export", null)).toEqual(["1201"])
    expect(keys("story 1202", null)).toEqual(["1202"])
    expect(keys("grace", null)).toEqual(["1202"])
    expect(keys("", "mine")).toEqual(["1201"])
  })
})
