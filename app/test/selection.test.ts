import { describe, expect, it } from "vitest"
import type { Run } from "../src/renderer/frame.ts"
import { cellsOf, columnsOn, lineAt, selectedText, wordAt } from "../src/renderer/selection.ts"

const run = (text: string, changes: Partial<Run> = {}): Run => ({
  text,
  fg: 256,
  bg: 257,
  flags: 0,
  cells: text.length,
  ...changes,
})

const accented = "é"

const wide = [run("中", { cells: 1, flags: 32 }), run("", { cells: 1, flags: 64 }), run("文", { cells: 1, flags: 32 })]

describe("selecting in the grid", () => {
  it("gives each cell its character, with nothing in a wide character's spacer", () => {
    expect(cellsOf([run(`${accented}x`, { cells: 2 }), ...wide])).toEqual([accented, "x", "中", "", "文"])
  })

  it("selects backwards as well as forwards", () => {
    const backwards = { anchor: { line: 2, column: 3 }, focus: { line: 0, column: 5 } }
    expect(columnsOn(backwards, 0, 10)).toEqual([5, 9])
    expect(columnsOn(backwards, 1, 10)).toEqual([0, 9])
    expect(columnsOn(backwards, 2, 10)).toEqual([0, 3])
    expect(columnsOn(backwards, 3, 10)).toBeUndefined()
  })

  it("copies the selected cells, one row per line, without trailing padding", () => {
    const lines = [[run("$ ls -la    ")], [run("total 8     ")], [run("drwx  app   ")]]
    expect(selectedText(lines, { anchor: { line: 0, column: 2 }, focus: { line: 2, column: 3 } })).toBe(
      "ls -la\ntotal 8\ndrwx",
    )
  })

  it("picks a word by double-click, keeping paths whole and wide characters together", () => {
    const runs = [run('cat "~/src/a.txt" | wc')]
    expect(wordAt(runs, { line: 0, column: 9 })).toEqual({
      anchor: { line: 0, column: 5 },
      focus: { line: 0, column: 15 },
    })
    expect(wordAt([run("x "), ...wide], { line: 0, column: 3 })).toEqual({
      anchor: { line: 0, column: 2 },
      focus: { line: 0, column: 4 },
    })
  })

  it("picks the whole row by triple-click", () => {
    expect(lineAt(4, 80)).toEqual({ anchor: { line: 4, column: 0 }, focus: { line: 4, column: 79 } })
  })
})
