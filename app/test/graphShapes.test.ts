import { describe, expect, it } from "vitest"
import { NodeShape } from "../src/generated/mozaic_ui.ts"
import { NODE } from "../src/renderer/graph.ts"
import { outlines } from "../src/renderer/graphShapes.ts"

const SHAPES = NodeShape.literals

describe("a node's outline", () => {
  it("is drawn for each of Mermaid's fourteen flowchart shapes", () => {
    expect(SHAPES).toHaveLength(14)
    for (const shape of SHAPES) expect(outlines(shape, NODE.w)[0]?.startsWith("M")).toBe(true)
  })

  it("adds a second line to the shapes that have inner marks", () => {
    expect(outlines("cylinder", NODE.w)).toHaveLength(2)
    expect(outlines("subroutine", NODE.w)).toHaveLength(2)
    expect(outlines("doubleCircle", NODE.w)).toHaveLength(2)
    expect(outlines("rhombus", NODE.w)).toHaveLength(1)
  })

  it("follows the node's width", () => {
    expect(outlines("stadium", 200)[0]).toContain("H180")
    expect(outlines("rhombus", 200)[0]).toContain("L199.25 20")
  })
})
