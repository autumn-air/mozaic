// @vitest-environment jsdom
import { readdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { act, createElement } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { TooltipHost } from "../src/renderer/kit/Tooltip.tsx"
import { tip } from "../src/renderer/kit/tip.ts"
import { delayFor, HOVER_DELAY, placedTip, WARM_FOR } from "../src/renderer/kit/tooltipTiming.ts"

const roots: Root[] = []

beforeEach(() => {
  vi.useFakeTimers()
})

afterEach(() => {
  for (const root of roots.splice(0)) act(() => root.unmount())
  document.body.innerHTML = ""
  vi.useRealTimers()
})

const drawn = () => {
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  roots.push(root)
  act(() =>
    root.render([
      createElement("button", { key: "zoom", type: "button", ...tip("Zoom in") }, "+"),
      createElement("button", { key: "fit", type: "button", ...tip("Fit all panels") }, "Fit"),
      createElement("button", { key: "plain", type: "button" }, "Plain"),
      createElement(TooltipHost, { key: "host" }),
    ]),
  )
  const [zoom, fit, plain] = host.querySelectorAll("button")
  if (!zoom || !fit || !plain) throw new Error("no buttons")
  return { zoom, fit, plain }
}

const shown = () => document.querySelector("[role=tooltip]")?.textContent ?? null

const fired = (target: Element, type: string, init: MouseEventInit = {}) =>
  act(() => {
    target.dispatchEvent(new MouseEvent(type, { bubbles: true, ...init }))
  })

const waited = (ms: number) =>
  act(() => {
    vi.advanceTimersByTime(ms)
  })

describe("a tip", () => {
  it("marks an element with its words for the host and for screen readers", () => {
    expect(tip("Zoom in")).toEqual({ "data-tip": "Zoom in", "aria-description": "Zoom in" })
    expect(tip(null)).toEqual({})
    expect(tip(undefined)).toEqual({})
    expect(tip("")).toEqual({})
  })
})

describe("a tooltip's timing", () => {
  it("waits on hover, but not on focus or right after another one hid", () => {
    expect(delayFor("hover", 10_000, -Infinity)).toBe(HOVER_DELAY)
    expect(delayFor("focus", 10_000, -Infinity)).toBe(0)
    expect(delayFor("hover", 10_000, 10_000 - WARM_FOR + 1)).toBe(0)
    expect(delayFor("hover", 10_000, 10_000 - WARM_FOR)).toBe(HOVER_DELAY)
  })
})

describe("a tooltip's place", () => {
  const edges = { right: 800, bottom: 600 }
  const size = { width: 100, height: 24 }

  it("sits centered below what it names", () => {
    expect(placedTip({ left: 200, top: 100, right: 240, bottom: 124 }, size, edges)).toEqual({ x: 170, y: 130 })
  })

  it("goes above when there's no room below, and stays inside the window's sides", () => {
    expect(placedTip({ left: 200, top: 580, right: 240, bottom: 598 }, size, edges)).toEqual({ x: 170, y: 550 })
    expect(placedTip({ left: 0, top: 100, right: 20, bottom: 124 }, size, edges).x).toBe(4)
    expect(placedTip({ left: 780, top: 100, right: 800, bottom: 124 }, size, edges).x).toBe(700)
  })
})

describe("the tooltip host", () => {
  it("shows a tip after resting on it, and hides it when the pointer leaves", () => {
    const { zoom, plain } = drawn()
    fired(zoom, "pointerover")
    waited(HOVER_DELAY - 1)
    expect(shown()).toBeNull()
    waited(1)
    expect(shown()).toBe("Zoom in")
    fired(zoom, "pointerout", { relatedTarget: plain })
    expect(shown()).toBeNull()
  })

  it("moves straight to the next tip while one has just been showing", () => {
    const { zoom, fit } = drawn()
    fired(zoom, "pointerover")
    waited(HOVER_DELAY)
    fired(zoom, "pointerout", { relatedTarget: fit })
    fired(fit, "pointerover")
    expect(shown()).toBe("Fit all panels")
  })

  it("stays hidden when its words are the element's own and shown in full, and shows them once they're cut", () => {
    Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
    const host = document.createElement("div")
    document.body.append(host)
    const root = createRoot(host)
    roots.push(root)
    act(() =>
      root.render([
        createElement("button", { key: "tab", type: "button", ...tip("Overview") }, "Overview"),
        createElement(TooltipHost, { key: "host" }),
      ]),
    )
    const tab = host.querySelector("button")
    if (!tab) throw new Error("no tab")
    fired(tab, "pointerover")
    waited(HOVER_DELAY)
    expect(shown()).toBeNull()
    fired(tab, "pointerout", { relatedTarget: document.body })
    Object.defineProperty(tab, "scrollWidth", { value: 120 })
    Object.defineProperty(tab, "clientWidth", { value: 80 })
    fired(tab, "pointerover")
    waited(HOVER_DELAY)
    expect(shown()).toBe("Overview")
  })

  it("never shows for an element without a tip", () => {
    const { plain } = drawn()
    fired(plain, "pointerover")
    waited(HOVER_DELAY * 2)
    expect(shown()).toBeNull()
  })

  it("hides on Escape and on a press", () => {
    const { zoom } = drawn()
    fired(zoom, "pointerover")
    waited(HOVER_DELAY)
    act(() => {
      document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }))
    })
    expect(shown()).toBeNull()
    fired(zoom, "pointerout", { relatedTarget: document.body })
    fired(zoom, "pointerover")
    waited(HOVER_DELAY)
    expect(shown()).toBe("Zoom in")
    fired(zoom, "pointerdown")
    expect(shown()).toBeNull()
  })
})

describe("the tooltip's styles", () => {
  it("float above everything and never take the pointer", () => {
    const css = readFileSync(join(import.meta.dirname, "../src/renderer/styles/kit/tooltip.css"), "utf8")
    expect(css).toMatch(/\.overlay > \.kit-tooltip \{[^}]*pointer-events: none;/)
  })
})

const RENDERER = join(import.meta.dirname, "../src/renderer")

const tagEnd = (source: string, from: number) => {
  let depth = 0
  for (let at = from; at < source.length; at++) {
    const char = source[at]
    if (char === "{") depth++
    else if (char === "}") depth--
    else if (char === ">" && depth === 0) return at
  }
  return source.length
}

const titledElements = (file: string) => {
  const source = readFileSync(join(RENDERER, file), "utf8")
  return [...source.matchAll(/<[a-z][a-z0-9]*\b/g)]
    .filter((tag) => /\stitle=/.test(source.slice(tag.index, tagEnd(source, tag.index + tag[0].length))))
    .map((tag) => `${file}:${source.slice(0, tag.index).split("\n").length}`)
}

describe("the window's elements", () => {
  it("show their tips through the host, never the system's title", () => {
    const files = readdirSync(RENDERER, { recursive: true, encoding: "utf8" }).filter((file) => file.endsWith(".tsx"))
    expect(files.flatMap(titledElements)).toEqual([])
  })
})
