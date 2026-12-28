// @vitest-environment jsdom
import { act } from "react"
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest"
import type { Action, Block } from "../src/generated/mozaic_ui.ts"
import { foldedCrumbs } from "../src/renderer/crumbFold.ts"
import { click, closeKits, drawnKit, settled, stubBrowser } from "./kitHarness.ts"

beforeAll(stubBrowser)
afterEach(() => {
  vi.restoreAllMocks()
  closeKits()
})

const to = (label: string): Action => ({
  label,
  request: `x/to-${label}`,
  payload: "{}",
  strm: null,
  confirm: null,
  emphasis: null,
  icon: null,
  hint: null,
})

const trail: Block = {
  _tag: "breadcrumbs",
  value: [
    { label: "Extensions", request: to("Extensions") },
    { label: "git", request: to("git") },
    { label: "Settings", request: to("Settings") },
    { label: "Build", request: null },
  ],
}

const laidOut = (room: number) => {
  vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(60)
  vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(room)
}

const crumbs = (host: Element) => [...host.querySelectorAll("ol .kit-crumb")].map((each) => each.textContent)

describe("folding a trail", () => {
  it("folds nothing that fits, then the fewest steps after the first", () => {
    const widths = [60, 60, 60, 60]
    expect(foldedCrumbs(widths, 300, 20, 10)).toBe(0)
    expect(foldedCrumbs(widths, 240, 20, 10)).toBe(1)
    expect(foldedCrumbs(widths, 170, 20, 10)).toBe(2)
    expect(foldedCrumbs(widths, 10, 20, 10)).toBe(2)
    expect(foldedCrumbs([60, 60], 10, 20, 10)).toBe(0)
  })
})

describe("breadcrumbs", () => {
  it("show every step when they fit, the last as the page you're on", () => {
    laidOut(1000)
    const { host } = drawnKit([trail])
    expect(crumbs(host)).toEqual(["Extensions", "git", "Settings", "Build"])
    expect(host.querySelector('[aria-current="page"]')?.textContent).toBe("Build")
  })

  it("fold the middle into … when too wide, whose menu reaches the hidden steps", async () => {
    laidOut(250)
    const { host, sent } = drawnKit([trail])
    expect(crumbs(host)).toEqual(["Extensions", "…", "Build"])
    act(() => host.querySelector<HTMLButtonElement>(".kit-trail ol .kit-crumb-more")?.click())
    const items = [...document.querySelectorAll('[role="menuitem"]')]
    expect(items.map((each) => each.textContent)).toEqual(["git", "Settings"])
    click(items[0])
    await settled()
    expect(sent.map(({ typ }) => typ)).toEqual(["x/to-git"])
  })
})
