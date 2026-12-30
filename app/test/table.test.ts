// @vitest-environment jsdom
import { act } from "react"
import { afterEach, beforeAll, describe, expect, it } from "vitest"
import type { Action, Block, TypedCell, TypedRow } from "../src/generated/mozaic_ui.ts"
import { nextSorting, sortedRows, tableRows } from "../src/renderer/tableSort.ts"
import { tableSorts } from "../src/renderer/tableSorts.ts"
import { buttonNamed, click, closeKits, drawnKit, settled, stubBrowser } from "./kitHarness.ts"

const stored = new Map<string, string>()

beforeAll(() => {
  stubBrowser()
})
afterEach(() => {
  closeKits()
  stored.clear()
})

const cell = (text: string, more: Partial<TypedCell> = {}): TypedCell => ({
  kind: "text",
  text,
  sort: null,
  tone: null,
  request: null,
  ...more,
})

const action = (label: string, request: string): Action => ({
  label,
  request,
  payload: "{}",
  strm: null,
  confirm: null,
  emphasis: null,
  icon: null,
  hint: null,
})

const row = (name: string, time: string, seconds: string, actions: readonly Action[] = []): TypedRow => ({
  key: name,
  actions,
  cells: [
    cell(name, { kind: "link", request: action(name, `x/open-${name}`) }),
    cell(time, { kind: "number", sort: seconds }),
  ],
})

const table = (cells: readonly TypedRow[], more: Partial<Extract<Block, { _tag: "table" }>> = {}): Block => ({
  _tag: "table",
  columns: ["Name", "Time"],
  rows: [],
  cells,
  sortable: [0, 1],
  sorted: null,
  selectable: null,
  ...more,
})

const builds = [row("b", "1m 12s", "72"), row("a", "38s", "38"), row("c", "58s", "58")]

const names = (host: Element) => [...host.querySelectorAll("tbody tr td:first-child")].map((each) => each.textContent)

const sortButton = (host: Element, column: string) =>
  [...host.querySelectorAll<HTMLButtonElement>(".kit-sort")].find((each) => each.textContent?.startsWith(column))

describe("sorting a table's rows", () => {
  const plain = (rows: string[][]) =>
    tableRows({ columns: [], rows, cells: null, sortable: null, sorted: null, selectable: null })
  const rows = (cells: readonly string[]) => plain(cells.map((each) => [each]))
  const texts = (sorted: ReturnType<typeof sortedRows>) => sorted.map(({ texts }) => texts[0])

  it("sorts numbers by size and words as words", () => {
    expect(texts(sortedRows(rows(["10", "9", "1,200"]), { column: 0, descending: false }))).toEqual([
      "9",
      "10",
      "1,200",
    ])
    expect(texts(sortedRows(rows(["b10", "B9", "a"]), { column: 0, descending: false }))).toEqual(["a", "B9", "b10"])
  })

  it("keeps equal rows in the order given, both ways", () => {
    const tied = plain([
      ["1", "first"],
      ["0", "x"],
      ["1", "second"],
    ])
    const seconds = (descending: boolean) => sortedRows(tied, { column: 0, descending }).map(({ texts }) => texts[1])
    expect(seconds(false)).toEqual(["x", "first", "second"])
    expect(seconds(true)).toEqual(["first", "second", "x"])
  })

  it("reverses on a second click of the same column and starts ascending on another", () => {
    expect(nextSorting(null, 1)).toEqual({ column: 1, descending: false })
    expect(nextSorting({ column: 1, descending: false }, 1)).toEqual({ column: 1, descending: true })
    expect(nextSorting({ column: 1, descending: true }, 0)).toEqual({ column: 0, descending: false })
  })
})

describe("a typed table", () => {
  it("sorts by a number's sort key when its title is clicked, and says so", () => {
    const { host } = drawnKit([table(builds)])
    click(sortButton(host, "Time"))
    expect(names(host)).toEqual(["a", "c", "b"])
    expect(host.querySelector('th[aria-sort="ascending"]')?.textContent).toContain("Time")
    click(sortButton(host, "Time"))
    expect(names(host)).toEqual(["b", "c", "a"])
  })

  it("remembers the sort for the panel", () => {
    const first = drawnKit([table(builds, { columns: ["Name", "Took"] })])
    click(sortButton(first.host, "Name"))
    tableSorts.flush()
    closeKits()
    expect(names(drawnKit([table(builds, { columns: ["Name", "Took"] })]).host)).toEqual(["a", "b", "c"])
  })

  it("opens sorted as the block says until you sort it", () => {
    const { host } = drawnKit([table(builds, { columns: ["Name", "Ran"], sorted: { column: 1, descending: true } })])
    expect(names(host)).toEqual(["b", "c", "a"])
  })

  it("sends a link cell's request", async () => {
    const { host, sent } = drawnKit([table(builds)])
    click(buttonNamed(host, "a"))
    await settled()
    expect(sent.map(({ typ }) => typ)).toEqual(["x/open-a"])
  })

  it("shows a row's first button and the rest under ⋯", async () => {
    const { host, sent } = drawnKit([
      table([row("a", "1s", "1", [action("Open", "x/open"), action("Stop", "x/stop")])]),
    ])
    expect(buttonNamed(host, "Stop")).toBeUndefined()
    act(() => host.querySelector<HTMLButtonElement>('[aria-label="More for a"]')?.click())
    const item = [...document.querySelectorAll('[role="menuitem"]')].find((each) => each.textContent === "Stop")
    click(item)
    click(buttonNamed(host, "Open"))
    await settled()
    expect(sent.map(({ typ }) => typ)).toEqual(["x/stop", "x/open"])
  })

  it("ticks typed rows in the order shown and sends their keys", async () => {
    const { host, sent } = drawnKit([
      table(builds, {
        columns: ["Name", "Built"],
        selectable: { field: "keys", actions: [action("Re-run", "x/rerun")], onRequest: null },
      }),
    ])
    click(sortButton(host, "Name"))
    click(host.querySelector('input[aria-label="Select all"]'))
    click(buttonNamed(host, "Re-run"))
    await settled()
    expect(sent[0]?.payload).toEqual({ keys: ["a", "b", "c"] })
  })

  it("draws plain rows as it always did", () => {
    const { host } = drawnKit([
      {
        _tag: "table",
        columns: ["A", "B"],
        rows: [["x", "1"]],
        cells: null,
        sortable: null,
        sorted: null,
        selectable: null,
      },
    ])
    expect(host.querySelector(".kit-sort")).toBeNull()
    expect(host.querySelectorAll("th")).toHaveLength(2)
    expect(host.querySelector("tbody")?.textContent).toBe("x1")
  })
})
