import { describe, expect, it } from "vitest"
import { laidOut, layered, NODE, ranks } from "../src/renderer/graph.ts"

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
})
