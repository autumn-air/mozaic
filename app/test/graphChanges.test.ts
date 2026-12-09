import { readFileSync } from "node:fs"
import { describe, expect, it } from "vitest"
import { Change, type GraphEdge, type GraphNode } from "../src/generated/mozaic_ui.ts"
import { CHANGES, changesIn, chipText } from "../src/renderer/graphChanges.ts"

const node = (id: string, change: Change | null = null): GraphNode => ({
  id,
  label: id,
  detail: null,
  tone: null,
  action: null,
  shape: null,
  change,
  at: null,
})
const edge = (from: string, to: string, extra: Partial<GraphEdge> = {}): GraphEdge => ({
  from,
  to,
  style: "solid",
  faint: false,
  label: null,
  ends: null,
  change: null,
  ...extra,
})

describe("a graph's changes", () => {
  it("name every change the interface knows", () => {
    expect(CHANGES).toEqual(Change.literals)
  })

  it("list only the changes it uses, so the key stays away from graphs that use none", () => {
    expect(changesIn({ label: "g", nodes: [node("a"), node("b")], edges: [edge("a", "b")] })).toEqual([])
    expect(
      changesIn({
        label: "g",
        nodes: [node("a", "removed"), node("b")],
        edges: [edge("a", "b", { change: "added" })],
      }),
    ).toEqual(["added", "removed"])
  })

  it("mark an arrow's chip in the outlines style, and add a chip to an arrow that has no words", () => {
    expect(chipText(edge("a", "b", { label: "GET", change: "added" }), "outlines")).toBe("+ GET")
    expect(chipText(edge("a", "b", { change: "removed" }), "outlines")).toBe("−")
    expect(chipText(edge("a", "b", { label: "GET", change: "changed" }), "tint")).toBe("GET")
    expect(chipText(edge("a", "b", { change: "changed" }), "tint")).toBeNull()
    expect(chipText(edge("a", "b"), "outlines")).toBeNull()
  })
})

type Theme = { id: string; colors: Record<string, string> }
type Rgb = [number, number, number]

const channel = (value: number) => (value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4)
const parse = (color: string): Rgb => [1, 3, 5].map((at) => Number.parseInt(color.slice(at, at + 2), 16)) as Rgb
const luminance = ([r, g, b]: Rgb) => 0.2126 * channel(r / 255) + 0.7152 * channel(g / 255) + 0.0722 * channel(b / 255)
const contrast = (a: Rgb, b: Rgb) => {
  const [lighter = 0, darker = 0] = [luminance(a), luminance(b)].sort((x, y) => y - x)
  return (lighter + 0.05) / (darker + 0.05)
}
const mix = (first: string | Rgb, percent: number, second: string | Rgb): Rgb => {
  const [a, b] = [typeof first === "string" ? parse(first) : first, typeof second === "string" ? parse(second) : second]
  return a.map((value, at) => value * (percent / 100) + (b[at] ?? 0) * (1 - percent / 100)) as Rgb
}

const themes: Theme[] = readFileSync(new URL("../../extensions/canvas/mozaic.toml", import.meta.url), "utf8")
  .split(/^\[\[theme\]\]$/m)
  .slice(1)
  .map((chunk) => {
    const theme: Theme = { id: "", colors: {} }
    let section = ""
    for (const line of chunk.split("\n")) {
      const heading = /^\[([^\]]+)\]/.exec(line)
      if (heading) section = heading[1] ?? ""
      const pair = /^([a-z-]+)\s*=\s*"([^"]*)"/.exec(line)
      if (!pair) continue
      const [, key = "", value = ""] = pair
      if (section === "" && key === "id") theme.id = value
      if (section === "theme.palette" || section === "theme.roles") theme.colors[key] = value
    }
    return theme
  })
  .filter((theme) => theme.id !== "")

const COLORS = { added: "green", changed: "blue", removed: "red" } as const

describe("the change colors", () => {
  for (const theme of themes) {
    const at = (name: string) => theme.colors[name] ?? "#000000"
    const grounds = [at("bg"), at("surface"), at("surface-sunken")]

    it(`keep a tinted node's words readable in ${theme.id}`, () => {
      for (const [change, name] of Object.entries(COLORS)) {
        for (const ground of grounds) {
          const tinted = mix(at(name), 18, ground)
          const words = mix(at(name), 40, at("fg"))
          expect(contrast(words, tinted), `${theme.id} ${change} on ${ground}`).toBeGreaterThanOrEqual(4.5)
        }
      }
    })

    it(`keep an outline and its mark visible on every ground in ${theme.id}`, () => {
      for (const [change, name] of Object.entries(COLORS)) {
        for (const ground of grounds) {
          const line = mix(at(name), 50, at("fg"))
          expect(contrast(line, parse(ground)), `${theme.id} ${change} on ${ground}`).toBeGreaterThanOrEqual(4.5)
        }
      }
    })
  }
})

describe("a diagram's shapes on the canvas", () => {
  for (const theme of themes) {
    const at = (name: string) => theme.colors[name] ?? "#000000"
    const fill = parse(theme.colors["panel-bg"] ?? at("surface"))
    const canvas = parse(theme.colors["canvas-bg"] ?? at("bg"))

    it(`keep a shape's label and detail readable on its fill in ${theme.id}`, () => {
      expect(contrast(parse(at("fg")), fill), `${theme.id} label`).toBeGreaterThanOrEqual(4.5)
      expect(contrast(parse(at("muted")), fill), `${theme.id} detail`).toBeGreaterThanOrEqual(4.5)
    })

    it(`keep a tinted shape's words readable on its fill in ${theme.id}`, () => {
      for (const [change, name] of Object.entries(COLORS)) {
        const words = mix(at(name), 40, at("fg"))
        expect(contrast(words, mix(at(name), 18, fill)), `${theme.id} ${change}`).toBeGreaterThanOrEqual(4.5)
      }
    })

    it(`keep the diagram's name readable on the canvas in ${theme.id}`, () => {
      expect(contrast(parse(at("muted")), canvas), `${theme.id} name`).toBeGreaterThanOrEqual(4.5)
    })
  }
})
