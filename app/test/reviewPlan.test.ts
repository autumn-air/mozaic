import { describe, expect, it } from "vitest"
import { reviewedCommits, reviewProblem } from "../../scripts/reviewPlan.ts"

const head = "a".repeat(40)
const older = "b".repeat(40)
const noLine = 'no "Reviewed: <full commit sha>" line'

const body = (...lines: readonly string[]) => ["## What changed", "A change.", "", ...lines].join("\n")

describe("a pull request's review", () => {
  it("passes when its Review section names the latest commit", () => {
    expect(reviewProblem(body("## Review", "", `Reviewed: ${head}`, "", "Found nothing."), head)).toBeNull()
  })

  it("passes whatever the case of the sha and the heading", () => {
    expect(reviewProblem(body("## review", `**Reviewed:** ${head.toUpperCase()}`), head)).toBeNull()
  })

  it("passes when the line is a list item or in code ticks", () => {
    expect(reviewProblem(body("### Review", `- Reviewed: \`${head}\``), head)).toBeNull()
  })

  it("passes when an older line stays beside the current one", () => {
    expect(reviewProblem(body("## Review", `Reviewed: ${older}`, `Reviewed: ${head}`), head)).toBeNull()
  })

  it("says there is no section when the description has none", () => {
    expect(reviewProblem(body(`Reviewed: ${head}`), head)).toContain('no "## Review" section')
  })

  it("says there is no line when the section names no commit", () => {
    expect(reviewProblem(body("## Review", "Found nothing."), head)).toContain(noLine)
  })

  it("says the review is stale when it names an older commit", () => {
    const problem = reviewProblem(body("## Review", `Reviewed: ${older}`), head)
    expect(problem).toContain("bbbbbbb")
    expect(problem).toContain("aaaaaaa")
    expect(problem).toContain("/review-pr")
  })

  it("does not take a shortened sha for the commit", () => {
    expect(reviewProblem(body("## Review", `Reviewed: ${head.slice(0, 7)}`), head)).toContain(noLine)
  })

  it("ignores a line outside the Review section", () => {
    expect(reviewProblem(body(`Reviewed: ${head}`, "## Review", "Found nothing."), head)).toContain(noLine)
  })

  it("stops reading the section at the next heading", () => {
    const text = body("## Review", "Found nothing.", "## How it was checked", `Reviewed: ${head}`)
    expect(reviewProblem(text, head)).toContain(noLine)
  })

  it("ignores the template's comments", () => {
    const text = body("## Review", `<!-- Reviewed: ${head} -->`)
    expect(reviewedCommits(text)).toEqual([])
    expect(reviewProblem(text, head)).toContain(noLine)
  })

  it("handles an empty description", () => {
    expect(reviewProblem("", head)).toContain('no "## Review" section')
  })
})
