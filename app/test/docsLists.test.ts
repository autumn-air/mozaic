import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import { allProblems, type ListSpec, listProblems, sortedList } from "../../scripts/docs-lists.ts"

const root = fileURLToPath(new URL("../..", import.meta.url))

const spec: ListSpec = {
  name: "notes",
  file: "notes.md",
  heading: /^## Progress$/,
  entry: /^- /,
  orderedFrom: 0,
}

const notes = (...entries: readonly string[]) =>
  ["# Notes", "", "## Progress", ...entries, "", "## Done", ""].join("\n")

describe("the decision lists", () => {
  it("are in order, once each, and complete in the repository's docs", () => {
    expect(allProblems((file) => readFileSync(`${root}${file}`, "utf8"))).toEqual([])
  })

  it("have a way to say a D number is out of order", () => {
    const text = notes("- **A** (D2).", "- **B** (D1).")
    expect(listProblems(text, spec)).toEqual(["notes.md:5: the notes has D1 after D2: - **B** (D1)."])
  })

  it("have a way to say a D number is there twice", () => {
    const text = notes("- **A** (D1).", "- **A, edited** (D1).")
    expect(listProblems(text, spec)).toHaveLength(1)
    expect(listProblems(text, spec)[0]).toContain("D1 twice")
  })

  it("sort by D number, keeping each entry's own lines and what's between", () => {
    const text = notes("- **C** (D3).", "  more of C", "- **A** (D1).", "- **B** (D2).")
    expect(sortedList(text, spec)).toBe(notes("- **A** (D1).", "- **B** (D2).", "- **C** (D3).", "  more of C"))
  })

  it("keep an entry with no D number after the one before it", () => {
    const text = notes("- **B** (D2).", "- a note with none", "- **A** (D1).")
    expect(sortedList(text, spec)).toBe(notes("- **A** (D1).", "- **B** (D2).", "- a note with none"))
  })

  it("leave what's before the ordered part alone", () => {
    const text = notes("- **Old** (D9).", "- **Older** (D5).", "- **A** (D10).", "- **B** (D20).")
    const from = { ...spec, orderedFrom: 10 }
    expect(listProblems(text, from)).toEqual([])
    expect(sortedList(text, from)).toBe(text)
  })
})
