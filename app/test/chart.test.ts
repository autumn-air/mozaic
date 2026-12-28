// @vitest-environment jsdom
import { act } from "react"
import { afterEach, beforeAll, describe, expect, it } from "vitest"
import type { Block, Chart } from "../src/generated/mozaic_ui.ts"
import { pathOf, plotted } from "../src/renderer/chartPlot.ts"
import { said, sampled, spanOf, spread, stacks, thinned } from "../src/renderer/chartScale.ts"
import { closeKits, drawnKit, stubBrowser } from "./kitHarness.ts"

beforeAll(stubBrowser)
afterEach(closeKits)

const chart = (more: Partial<Chart> = {}): Block => ({
  _tag: "chart",
  title: "Build time",
  kind: "line",
  series: [{ label: "Seconds", points: [48, 58, 38], tone: null }],
  x: { labels: ["Mon", "Tue", "Wed"], unit: "s" },
  summary: "Build time fell from 48s to 38s",
  stacked: false,
  grid: null,
  area: null,
  ...more,
})

const data = (more: Partial<Chart> = {}) => chart(more) as unknown as Chart

describe("chart scales", () => {
  it("rounds to nice ticks, from zero for bars only", () => {
    expect(spanOf([38, 58], false)).toEqual({ low: 30, high: 60, ticks: [30, 40, 50, 60] })
    expect(spanOf([4, 9], true)).toEqual({ low: 0, high: 10, ticks: [0, 5, 10] })
  })

  it("gives equal values and no values a span", () => {
    expect(spanOf([5, 5], false)).toMatchObject({ low: 4, high: 6 })
    expect(spanOf([0, 0], true)).toMatchObject({ low: 0, high: 1 })
    expect(spanOf([], false).ticks.length).toBeGreaterThan(1)
  })

  it("keeps a long series to 300 points, spikes among them", () => {
    const long = Array.from({ length: 1000 }, (_, at) => (at === 501 ? 99 : 1))
    const kept = sampled(long)
    expect(kept).toHaveLength(300)
    expect(kept).toContain(501)
    expect(sampled([1, 2])).toEqual([0, 1])
  })

  it("piles stacks, spreads names apart, and thins labels", () => {
    expect(
      stacks(
        [
          [1, 2],
          [3, 1],
        ],
        2,
      )[1],
    ).toEqual([
      { from: 1, to: 4 },
      { from: 2, to: 3 },
    ])
    expect(spread([50, 52, 51], 14, 0, 160)).toEqual([50, 78, 64])
    expect(thinned(["a", "a", "b", "c"], (at) => at * 30, 40).map(({ label }) => label)).toEqual(["a", "b"])
    expect(said(1200.5, "MB")).toBe("1,200.5 MB")
    expect(said(58, "s")).toBe("58s")
  })

  it("breaks a line where a point is missing", () => {
    const plot = plotted(data(), 400, String)
    expect(pathOf(plot, [1, Number.NaN, 2]).match(/M/g)).toHaveLength(2)
  })
})

describe("a chart", () => {
  const slider = (host: Element) => host.querySelector<HTMLInputElement>(".kit-chart-keys")
  const tip = (host: Element) => host.querySelector(".kit-chart-tip")?.textContent ?? null

  it("has a summary and every value in a table for screen readers", () => {
    const { host } = drawnKit([chart()])
    const described = slider(host)?.getAttribute("aria-describedby") ?? ""
    expect(document.getElementById(described)?.textContent).toBe("Build time fell from 48s to 38s")
    expect([...host.querySelectorAll("tbody td")].map((each) => each.textContent)).toEqual(["48s", "58s", "38s"])
  })

  it("reads a point with the keyboard and clears with Esc", () => {
    const { host } = drawnKit([chart()])
    act(() => slider(host)?.focus())
    expect(tip(host)).toBe("Wed38s")
    act(() => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(slider(host), "1")
      slider(host)?.dispatchEvent(new Event("input", { bubbles: true }))
    })
    expect(tip(host)).toBe("Tue58s")
    expect(slider(host)?.getAttribute("aria-valuetext")).toBe("Tue, 58s")
    act(() => {
      slider(host)?.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }))
    })
    expect(tip(host)).toBeNull()
  })

  it("names several lines at their ends and draws no key", () => {
    const two = [
      { label: "Compile", points: [20, 21], tone: null },
      { label: "Tests", points: [10, 11], tone: null },
    ]
    const { host } = drawnKit([chart({ series: two })])
    expect([...host.querySelectorAll(".kit-chart-name")].map((each) => each.textContent)).toEqual(["Compile", "Tests"])
    expect(host.querySelector(".kit-chart-key")).toBeNull()
    expect(host.querySelector(".kit-chart-area")).toBeNull()
  })

  it("draws stacked bars with a key, and sideways bars by name", () => {
    const results = [
      { label: "Passed", points: [4, 5], tone: "ok" as const },
      { label: "Failed", points: [0, 1], tone: "bad" as const },
    ]
    const { host } = drawnKit([chart({ kind: "bars", stacked: true, series: results })])
    expect(host.querySelectorAll("rect")).toHaveLength(4)
    expect(host.querySelector(".kit-chart-key")?.textContent).toBe("PassedFailed")
    closeKits()
    const sideways = drawnKit([chart({ kind: "barsSideways" })]).host
    expect([...sideways.querySelectorAll(".kit-chart-row-name")].map((each) => each.textContent)).toEqual([
      "Mon",
      "Tue",
      "Wed",
    ])
  })

  it("draws one point as a dot and no points as No data", () => {
    const one = drawnKit([chart({ series: [{ label: "a", points: [3], tone: null }] })]).host
    expect(one.querySelector("svg circle")).not.toBeNull()
    closeKits()
    const none = drawnKit([chart({ series: [{ label: "a", points: [], tone: null }] })]).host
    expect(none.textContent).toContain("No data")
  })

  it("draws a stat's trend as a small line named for screen readers", () => {
    const { host } = drawnKit([
      { _tag: "stats", value: [{ label: "Build", value: "38s", change: null, tone: "ok", trend: [48, 44, 38] }] },
    ])
    expect(host.querySelector(".kit-sparkline")?.getAttribute("aria-label")).toBe("Last 3 values, from 48 to 38")
  })
})
