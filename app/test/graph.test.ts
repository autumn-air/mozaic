import { readFileSync } from "node:fs"
import { describe, expect, it } from "vitest"
import {
  arrowKey,
  laidOut,
  layered,
  NODE,
  nodeWidth,
  placedLabels,
  ranks,
  SHAPES,
  shownEdgeLabel,
  sideRoom,
  wrappedTo,
} from "../src/renderer/graph.ts"

const arrow = (from: string, to: string) => ({ from, to })

describe("a graph's layout", () => {
  it("ranks a node one above the highest it points to, past any cycle", () => {
    const rank = ranks(["git", "agent", "terminal", "lone"], [arrow("git", "terminal"), arrow("agent", "git")])
    expect([...rank]).toEqual([
      ["terminal", 0],
      ["git", 1],
      ["agent", 2],
      ["lone", 0],
    ])
    const looped = ranks(["a", "b"], [arrow("a", "b"), arrow("b", "a")])
    expect(looped.get("a")).toBe(2)
  })

  it("puts users above what they use and pulls each beside its neighbors", () => {
    const layers = layered(["x", "y", "left", "right"], [arrow("y", "right"), arrow("x", "left"), arrow("x", "right")])
    expect(layers).toEqual([
      ["x", "y"],
      ["left", "right"],
    ])
  })

  it("centers each layer under the widest and curves arrows from bottom to top", () => {
    const laid = laidOut(["a", "b", "c"], [arrow("a", "b"), arrow("a", "c")])
    expect(laid.width).toBe(2 * NODE.w + 24)
    expect(laid.at.get("a")).toEqual({ x: (NODE.w + 24) / 2, y: 0 })
    expect(laid.at.get("c")?.y).toBe(NODE.h + 64)
    expect(laid.paths.get("a->b")).toBe("M 148 40 C 148 72 68 72 68 104")
  })

  it("routes an arrow that skips a layer through a slot of its own there, clear of the boxes", () => {
    const ids = ["top", "middle", "bottom"]
    const laid = laidOut(ids, [arrow("top", "middle"), arrow("middle", "bottom"), arrow("top", "bottom")])
    expect(layered(ids, [arrow("top", "middle"), arrow("middle", "bottom"), arrow("top", "bottom")])[1]).toHaveLength(2)
    const skip = laid.paths.get("top->bottom") ?? ""
    expect(skip.match(/ L /g)).toHaveLength(1)
    const middle = laid.at.get("middle")?.x ?? 0
    const through = Number(skip.split(" L ")[1]?.split(" ")[0])
    expect(through < middle || through > middle + NODE.w).toBe(true)
  })

  it("grows a node for a long label, up to twice as wide, and for shapes that hold less", () => {
    expect(nodeWidth({ label: "Plan" })).toBe(NODE.w)
    expect(nodeWidth({ label: "Court's saved settings for every run" })).toBeGreaterThan(NODE.w)
    expect(nodeWidth({ label: "x".repeat(200) })).toBe(2 * NODE.w)
    expect(nodeWidth({ label: "Member of a court?", shape: "rhombus" })).toBeGreaterThan(
      nodeWidth({ label: "Member of a court?" }),
    )
    expect(nodeWidth({ label: "Start", shape: "circle" })).toBeLessThan(NODE.w)
    expect(nodeWidth({ label: "Start", detail: "a long detail line that needs room too" })).toBeGreaterThan(NODE.w)
  })

  it("leaves a label measured as it draws room inside its shape's padding", () => {
    const measured = () => 100
    for (const shape of [undefined, "roundEdges", "stadium", "rhombus", "doubleCircle"] as const)
      expect(nodeWidth({ label: "Bond Codes page", shape }, measured)).toBeGreaterThanOrEqual(100 + sideRoom(shape))
    expect(nodeWidth({ label: "Bond Codes page", shape: "stadium" }, measured)).toBeGreaterThan(NODE.w)
  })

  it("keeps each shape's side room the padding and border its style gives it", () => {
    const css = readFileSync(new URL("../src/renderer/styles/kit/graph.css", import.meta.url), "utf8")
    const tokens = readFileSync(new URL("../src/renderer/styles/kit/tokens.css", import.meta.url), "utf8")
    const px = (value: string) => {
      const token = value.match(/^var\((--[\w-]+)\)$/)?.[1]
      const raw = token === undefined ? value : (tokens.match(new RegExp(`${token}:\\s*([\\d.]+)px`))?.[1] ?? "")
      return Number.parseFloat(raw)
    }
    const sides = (rule: string, before: number | undefined) => {
      const inline = rule.match(/padding-inline:\s*([^;]+);/)?.[1]
      if (inline !== undefined) return 2 * px(inline.trim())
      const padding = rule
        .match(/(?:^|\s)padding:\s*([^;]+);/)?.[1]
        ?.trim()
        .split(/\s+/)
      if (padding === undefined) return before
      const [, right = padding[0] ?? "0", , left = right] = padding
      return px(right) + px(left)
    }
    const across = (selector: string) =>
      [...css.matchAll(/([^{}]+)\{([^}]*)\}/g)]
        .filter(([, selectors = ""]) => selectors.split(",").some((each) => each.trim() === selector))
        .reduce<number | undefined>((before, [, , rule = ""]) => sides(rule, before), undefined)
    const kebab = (name: string) => name.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`)
    const base = across(".graph-node") ?? 0
    for (const shape of SHAPES) {
      const own = across(`.graph-node.s-${kebab(shape)}`) ?? base
      expect(sideRoom(shape), shape).toBeGreaterThanOrEqual(own + 2)
    }
    expect(sideRoom(undefined)).toBe(base + 2)
  })

  it("lays boxes of different widths side by side without overlap", () => {
    const widths = new Map([
      ["a", 200],
      ["b", 80],
    ])
    const laid = laidOut(["top", "a", "b"], [arrow("top", "a"), arrow("top", "b")], widths)
    const a = laid.at.get("a")?.x ?? 0
    const b = laid.at.get("b")?.x ?? 0
    expect(Math.abs(a - b)).toBeGreaterThanOrEqual(80)
    expect(laid.width).toBe(200 + 80 + 24)
  })

  it("wraps a layer too wide for the room into rows, each centered, the next layer below them all", () => {
    const ids = ["top", "a", "b", "c", "d"]
    const arrows = ["a", "b", "c", "d"].map((id) => arrow("top", id))
    const room = 2 * NODE.w + 24
    const laid = laidOut(ids, arrows, new Map(), room)
    const tops = ["a", "b", "c", "d"].map((id) => laid.at.get(id)?.y)
    expect(new Set(tops).size).toBe(2)
    expect(laid.at.get("top")?.y).toBe(0)
    expect(Math.min(...tops.map(Number))).toBe(NODE.h + 64)
    expect(ids.every((id) => laid.at.has(id))).toBe(true)
    expect(laid.paths.size).toBe(4)
  })

  it("routes an arrow to a wrapped row through a slot in the rows it passes, clear of their boxes", () => {
    const ids = ["top", "a", "b", "c", "d"]
    const laid = laidOut(
      ids,
      ["a", "b", "c", "d"].map((id) => arrow("top", id)),
      new Map(),
      2 * NODE.w + 24,
    )
    const below = ["a", "b", "c", "d"].filter((id) => (laid.at.get(id)?.y ?? 0) > NODE.h + 64)
    expect(below).toHaveLength(2)
    for (const id of below) expect(laid.paths.get(`top->${id}`)?.match(/ L /g)).toHaveLength(1)
  })

  it("wraps only in a frame narrower than 600 points", () => {
    expect(wrappedTo(320)).toBe(320)
    expect(wrappedTo(599)).toBe(599)
    expect(wrappedTo(600)).toBe(Number.POSITIVE_INFINITY)
    expect(wrappedTo(null)).toBe(Number.POSITIVE_INFINITY)
    expect(wrappedTo(0)).toBe(Number.POSITIVE_INFINITY)
  })

  it("keeps a node wider than the room in a row of its own", () => {
    const laid = laidOut(["a", "b"], [], new Map([["a", 2 * NODE.w]]), NODE.w)
    expect(laid.at.get("a")?.y).not.toBe(laid.at.get("b")?.y)
    expect(laid.width).toBe(2 * NODE.w)
  })

  it("cuts an edge label at 26 letters and keeps a shorter one whole", () => {
    expect(shownEdgeLabel("renew / release")).toBe("renew / release")
    expect(shownEdgeLabel("DocumentFor: split address, then lay out the rest")).toBe("DocumentFor: split address…")
    expect(shownEdgeLabel("a".repeat(26))).toBe("a".repeat(26))
  })

  it("leaves a larger gap between layers that hold a label", () => {
    const plain = laidOut(["a", "b"], [arrow("a", "b")])
    const labelled = laidOut(["a", "b"], [{ from: "a", to: "b", label: "yes" }])
    expect((labelled.at.get("b")?.y ?? 0) - (plain.at.get("b")?.y ?? 0)).toBe(20)
    expect(labelled.height).toBe(plain.height + 20)
  })

  it("draws two opposite arrows apart, on either side of the middle", () => {
    const laid = laidOut(["a", "b"], [arrow("a", "b"), arrow("b", "a")])
    const down = laid.paths.get(arrowKey(arrow("a", "b"))) ?? ""
    const up = laid.paths.get(arrowKey(arrow("b", "a"))) ?? ""
    const x = (path: string) => Number(path.split(" ")[1])
    const middle = (laid.at.get("a")?.x ?? 0) + NODE.w / 2
    expect(x(down)).toBeLessThan(middle)
    expect(x(up)).toBeGreaterThan(middle)
    const alone = laidOut(["a", "b"], [arrow("a", "b")])
    expect(x(alone.paths.get(arrowKey(arrow("a", "b"))) ?? "")).toBe(middle)
  })

  it("puts a label chip near the middle of its line, clear of nodes and other lines", () => {
    const arrows = [
      { from: "top", to: "left", label: "yes, clerk confirms" },
      { from: "top", to: "right", label: "no" },
    ]
    const laid = laidOut(["top", "left", "right"], arrows)
    const nodes = [...laid.at.values()].map((point) => ({ ...point, w: NODE.w, h: NODE.h }))
    const chips = [...laid.labels.values()]
    expect(chips).toHaveLength(2)
    const overlaps = (a: (typeof chips)[number], b: (typeof chips)[number]) =>
      a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
    for (const chip of chips) for (const node of nodes) expect(overlaps(chip, node)).toBe(false)
    const [first, second] = chips
    if (first && second) expect(overlaps(first, second)).toBe(false)
  })

  it("slides a chip along its line when the middle is taken by another line", () => {
    const line = (x: number) => Array.from({ length: 21 }, (_, at) => ({ x, y: at * 10 }))
    const crossing = Array.from({ length: 21 }, (_, at) => ({ x: at * 10, y: 100 }))
    const routes = new Map([
      ["mine", line(100)],
      ["other", crossing],
    ])
    const chip = placedLabels([{ key: "mine", w: 40, h: 18 }], routes, []).get("mine")
    expect(chip).toBeDefined()
    const touches = crossing.some(
      (p) => p.x > (chip?.x ?? 0) - 2 && p.x < (chip?.x ?? 0) + 42 && Math.abs(p.y - ((chip?.y ?? 0) + 9)) < 11,
    )
    expect(touches).toBe(false)
  })
})
