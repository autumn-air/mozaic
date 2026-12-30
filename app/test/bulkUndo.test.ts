// @vitest-environment jsdom
import { act } from "react"
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest"
import type { Action, Block, ListEntry } from "../src/generated/mozaic_ui.ts"
import { buttonNamed, click, closeKits, drawnKit, press, settled, stubBrowser } from "./kitHarness.ts"

beforeAll(stubBrowser)
afterEach(() => {
  vi.useRealTimers()
  closeKits()
})

const action = (label: string, request: string, more: Partial<Action> = {}): Action => ({
  label,
  request,
  payload: '{"from":"test"}',
  strm: null,
  confirm: null,
  emphasis: null,
  icon: null,
  hint: null,
  ...more,
})

const row = (key: string | null, label: string): ListEntry => ({
  row: { tone: null, label, detail: null, panel: null, at: null },
  actions: [],
  key,
  glyph: null,
  color: null,
  current: false,
  open: null,
  rename: null,
  menu: [],
  workspace: null,
  icon: null,
  controls: [],
  badges: [],
  edge: null,
  tags: [],
  group: null,
  mark: null,
  hint: null,
  detailLines: null,
  unfold: null,
})

const listing = (entries: readonly ListEntry[]): Block => ({
  _tag: "listing",
  entries,
  grouping: "asGiven",
  foldInFront: false,
  empty: null,
  reorder: null,
  stacked: null,
  foldGroups: null,
  selectable: { field: "keys", actions: [action("Dismiss", "x/dismiss")], onRequest: null },
})

const boxes = (host: Element) => [...host.querySelectorAll<HTMLInputElement>('input[aria-label^="Select "]')]

const rows = [row("a", "One"), row("b", "Two"), row("c", "Three"), row(null, "Unkeyed")]

describe("ticking rows of a listing", () => {
  it("has a box per keyed row, and a bar whose buttons show once one is ticked", () => {
    const { host } = drawnKit([listing(rows)])
    expect(boxes(host).map((box) => box.getAttribute("aria-label"))).toEqual([
      "Select all",
      "Select One",
      "Select Two",
      "Select Three",
    ])
    expect(buttonNamed(host, "Dismiss")).toBeUndefined()
    click(boxes(host)[1])
    expect(host.querySelector(".kit-bulk")?.textContent).toContain("1 selected")
    expect(buttonNamed(host, "Dismiss")).toBeDefined()
  })

  it("ticks a range with shift, all with the bar's box, and clears with Esc", () => {
    const { host } = drawnKit([listing(rows)])
    click(boxes(host)[1])
    click(boxes(host)[3], { shiftKey: true })
    expect(host.querySelector(".kit-bulk")?.textContent).toContain("3 selected")
    press(boxes(host)[2], "Escape")
    expect(boxes(host).every((box) => !box.checked)).toBe(true)
    click(boxes(host)[0])
    expect(host.querySelector(".kit-bulk")?.textContent).toContain("3 selected")
  })

  it("sends the ticked keys under the field, then clears", async () => {
    const { host, sent } = drawnKit([listing(rows)])
    click(boxes(host)[3])
    click(boxes(host)[1])
    click(buttonNamed(host, "Dismiss"))
    await settled()
    expect(sent).toEqual([{ strm: "app:x", typ: "x/dismiss", payload: { from: "test", keys: ["a", "c"] } }])
    expect(boxes(host).some((box) => box.checked)).toBe(false)
  })
})

const dismissing: Block = { _tag: "action", ...action("Go", "x/go") }

const undone = { label: "Dismissed 1 line", request: "x/back", payload: '{"keys":["a"]}', seconds: 5 }

const offered = async () => {
  const kit = drawnKit([dismissing], ({ typ }) => (typ === "x/go" ? { undo: undone } : null))
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"] })
  click(buttonNamed(kit.host, "Go"))
  await settled()
  return kit
}

const notice = (host: Element) => host.querySelector(".kit-undo")

describe("an undo a request answers with", () => {
  it("shows a notice whose Undo sends once and goes", async () => {
    const { host, sent } = await offered()
    expect(notice(host)?.textContent).toContain("Dismissed 1 line")
    const undo = buttonNamed(host, "Undo")
    click(undo)
    click(undo)
    await settled()
    expect(sent.slice(1)).toEqual([{ strm: "app:x", typ: "x/back", payload: { keys: ["a"] } }])
    expect(notice(host)).toBeNull()
  })

  it("goes after its seconds, and waits while pointed at or focused", async () => {
    const { host } = await offered()
    act(() => vi.advanceTimersByTime(4000))
    act(() => {
      notice(host)?.dispatchEvent(new MouseEvent("pointerover", { bubbles: true }))
    })
    act(() => vi.advanceTimersByTime(10000))
    expect(notice(host)).not.toBeNull()
    act(() => {
      notice(host)?.dispatchEvent(new MouseEvent("pointerout", { bubbles: true }))
    })
    act(() => buttonNamed(host, "Undo")?.focus())
    act(() => vi.advanceTimersByTime(10000))
    expect(notice(host)).not.toBeNull()
    act(() => buttonNamed(host, "Undo")?.blur())
    act(() => vi.advanceTimersByTime(999))
    expect(notice(host)).not.toBeNull()
    act(() => vi.advanceTimersByTime(1))
    expect(notice(host)).toBeNull()
  })

  it("draws none for an answer without one", async () => {
    const { host } = drawnKit([dismissing])
    click(buttonNamed(host, "Go"))
    await settled()
    expect(notice(host)).toBeNull()
  })
})
