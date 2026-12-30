// @vitest-environment jsdom
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest"
import type { Action, Block, ListEntry } from "../src/generated/mozaic_ui.ts"
import { registerOverlay } from "../src/renderer/overlays.ts"
import { buttonNamed, click, closeKits, drawnKit, press, settled, stubBrowser } from "./kitHarness.ts"

beforeAll(stubBrowser)
afterEach(() => {
  vi.useRealTimers()
  closeKits()
})

const dismiss: Action = {
  label: "Dismiss",
  request: "x/dismiss",
  payload: "{}",
  strm: null,
  confirm: null,
  emphasis: null,
  icon: null,
  hint: null,
}

const row = (key: string): ListEntry => ({
  row: { tone: null, label: key, detail: null, panel: null, at: null },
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

const heading: Block = {
  _tag: "section",
  title: "Inbox",
  count: null,
  folds: null,
  closed: null,
  sort: null,
  actions: [],
  priority: null,
  remember: null,
  check: null,
  rename: null,
}

const listing = (selectable = true): Block => ({
  _tag: "listing",
  entries: [row("one"), row("two")],
  grouping: "asGiven",
  foldInFront: false,
  empty: null,
  reorder: null,
  stacked: null,
  foldGroups: null,
  selectable: selectable ? { field: "keys", actions: [dismiss], onRequest: true } : null,
})

const boxes = (host: Element) => [...host.querySelectorAll<HTMLInputElement>('input[type="checkbox"]')]

describe("a list whose tick boxes wait for Select", () => {
  it("shows none until Select in its heading, and Done puts them away with their ticks", async () => {
    const { host } = drawnKit([heading, listing()])
    expect(boxes(host)).toHaveLength(0)
    expect(host.querySelector(".kit-tickrow")).toBeNull()
    const select = buttonNamed(host, "Select")
    expect(select?.closest(".kit-section")).not.toBeNull()
    click(select)
    await settled()
    expect(boxes(host)).toHaveLength(3)
    expect(document.activeElement?.getAttribute("aria-label")).toBe("Select all")
    click(boxes(host)[1])
    click(buttonNamed(host, "Done"))
    await settled()
    expect(boxes(host)).toHaveLength(0)
    expect(document.activeElement).toBe(buttonNamed(host, "Select"))
    click(buttonNamed(host, "Select"))
    expect(boxes(host).filter((box) => box.checked)).toHaveLength(0)
  })

  it("leaves on Escape, from the list or the heading's button", async () => {
    const { host } = drawnKit([heading, listing()])
    click(buttonNamed(host, "Select"))
    click(boxes(host)[1])
    press(boxes(host)[1], "Escape")
    await settled()
    expect(boxes(host)).toHaveLength(0)
    click(buttonNamed(host, "Select"))
    press(buttonNamed(host, "Done"), "Escape")
    expect(boxes(host)).toHaveLength(0)
  })

  it("goes quiet again once a bar button's request works", async () => {
    const { host, sent } = drawnKit([heading, listing()])
    click(buttonNamed(host, "Select"))
    click(boxes(host)[1])
    click(buttonNamed(host, "Dismiss"))
    await settled()
    expect(sent.map(({ payload }) => payload)).toEqual([{ keys: ["one"] }])
    expect(boxes(host)).toHaveLength(0)
    expect(buttonNamed(host, "Select")).toBeDefined()
  })

  it("starts quiet again when the list stops offering it and then offers it once more", () => {
    const { host, draw } = drawnKit([heading, listing()])
    click(buttonNamed(host, "Select"))
    draw([heading, listing(false)])
    expect(buttonNamed(host, "Done")).toBeUndefined()
    draw([heading, listing()])
    expect(boxes(host)).toHaveLength(0)
  })

  it("draws Select above a list that has no heading", () => {
    const { host } = drawnKit([listing()])
    click(buttonNamed(host, "Select"))
    expect(boxes(host)).toHaveLength(3)
  })
})

describe("Escape inside a popover", () => {
  it("leaves selecting, or clears the ticks, before it closes the popover", async () => {
    const close = vi.fn()
    const { host } = drawnKit([heading, listing()])
    const unregister = registerOverlay({ layer: "popover", element: host, opener: null, dismiss: close })
    click(buttonNamed(host, "Select"))
    press(buttonNamed(host, "Done"), "Escape")
    await settled()
    expect(boxes(host)).toHaveLength(0)
    expect(close).not.toHaveBeenCalled()
    press(buttonNamed(host, "Select"), "Escape")
    expect(close).toHaveBeenCalledOnce()
    unregister()
  })
})
