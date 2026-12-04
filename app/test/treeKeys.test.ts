import { describe, expect, it } from "vitest"
import { treeMove } from "../src/renderer/treeKeys.ts"

const rows = [
  { level: 1, expanded: true },
  { level: 2, expanded: null },
  { level: 2, expanded: false },
  { level: 1, expanded: null },
]

describe("a tree's keys", () => {
  it("move between visible rows, and Home and End go to the ends", () => {
    expect(treeMove("ArrowDown", rows, 0)).toEqual({ focus: 1 })
    expect(treeMove("ArrowDown", rows, 3)).toBeNull()
    expect(treeMove("ArrowUp", rows, 1)).toEqual({ focus: 0 })
    expect(treeMove("End", rows, 0)).toEqual({ focus: 3 })
    expect(treeMove("Home", rows, 3)).toEqual({ focus: 0 })
    expect(treeMove("ArrowDown", rows, -1)).toEqual({ focus: 0 })
  })

  it("open a closed folder with right and close an open one with left, else go in or up", () => {
    expect(treeMove("ArrowRight", rows, 2)).toEqual({ toggle: 2 })
    expect(treeMove("ArrowRight", rows, 0)).toEqual({ focus: 1 })
    expect(treeMove("ArrowRight", rows, 1)).toBeNull()
    expect(treeMove("ArrowLeft", rows, 0)).toEqual({ toggle: 0 })
    expect(treeMove("ArrowLeft", rows, 2)).toEqual({ focus: 0 })
    expect(treeMove("ArrowLeft", rows, 3)).toBeNull()
  })
})
