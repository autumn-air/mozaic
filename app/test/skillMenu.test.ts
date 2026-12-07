import { describe, expect, it } from "vitest"
import type { MenuGroup } from "../src/generated/mozaic_ui.ts"
import { chosen, entryAt, entryCount, hintAfter, menuWanted, sectioned, stepped } from "../src/renderer/skillMenu.ts"

const groups: readonly MenuGroup[] = [
  {
    title: "This project",
    detail: "mozaic/.claude/skills",
    entries: [{ name: "/review-pr", hint: null, description: "Review" }],
  },
  {
    title: "Yours",
    detail: null,
    entries: [
      { name: "/pr-tour", hint: "[PR number or URL]", description: "Explain" },
      { name: "/grilling", hint: null, description: "Grill" },
    ],
  },
]

describe("the menu on /", () => {
  it("opens for a / and the first word after it, and for nothing else", () => {
    expect(menuWanted("/")).toBe(true)
    expect(menuWanted("/pr-t")).toBe(true)
    expect(menuWanted("/pr-tour ")).toBe(false)
    expect(menuWanted("/pr-tour 123")).toBe(false)
    expect(menuWanted("explain /usr/bin")).toBe(false)
    expect(menuWanted("")).toBe(false)
  })

  it("numbers its rows across groups, so the arrows walk one list", () => {
    const sections = sectioned(groups)
    expect(sections.map(({ rows }) => rows.map(({ at }) => at))).toEqual([[0], [1, 2]])
    expect(entryCount(groups)).toBe(3)
    expect(entryAt(groups, 2)?.name).toBe("/grilling")
    expect(entryAt(groups, 3)).toBeUndefined()
  })

  it("wraps from the last row to the first and back", () => {
    expect(stepped(2, 1, 3)).toBe(0)
    expect(stepped(0, -1, 3)).toBe(2)
    expect(stepped(1, 1, 3)).toBe(2)
    expect(stepped(0, 1, 0)).toBe(0)
  })

  it("puts the name and a space in the field, and greys the hint until you type", () => {
    const [project, yours] = groups
    const tour = chosen(yours?.entries[0] ?? { name: "", hint: null, description: "" })
    expect(tour).toEqual({ text: "/pr-tour ", hint: "[PR number or URL]" })
    expect(hintAfter("/pr-tour ", tour)).toBe("[PR number or URL]")
    expect(hintAfter("/pr-tour 1", tour)).toBeNull()
    const review = chosen(project?.entries[0] ?? { name: "", hint: null, description: "" })
    expect(hintAfter(review.text, review)).toBeNull()
    expect(hintAfter("/pr-tour ", undefined)).toBeNull()
  })
})
