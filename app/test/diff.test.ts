import { describe, expect, it } from "vitest"
import { hunks, pairs, shownPath, unchangedBefore } from "../src/renderer/diff.ts"

const patch = [
  "diff --git a/src/app.rs b/src/app.rs",
  "--- a/src/app.rs",
  "+++ b/src/app.rs",
  "@@ -40,3 +40,4 @@ impl App {",
  "     pub fn new() -> Self {",
  "-        let cfg = load();",
  "+        let path = here();",
  "+        let cfg = load(path);",
  "     }",
  "@@ -90 +91 @@",
  "-old",
  "+new",
  "\\ No newline at end of file",
  "",
].join("\n")

describe("a patch", () => {
  it("reads its hunks with each line's old and new numbers", () => {
    const [first, second] = hunks(patch)
    expect(first?.lines.map((line) => [line.kind, line.old, line.new, line.text])).toEqual([
      ["context", 40, 40, "    pub fn new() -> Self {"],
      ["remove", 41, null, "        let cfg = load();"],
      ["add", null, 41, "        let path = here();"],
      ["add", null, 42, "        let cfg = load(path);"],
      ["context", 42, 43, "    }"],
    ])
    expect(second).toMatchObject({ oldStart: 90, oldLines: 1, newStart: 91, newLines: 1 })
    expect(second?.lines).toHaveLength(2)
  })

  it("counts the unchanged lines before each hunk", () => {
    const parsed = hunks(patch)
    expect([unchangedBefore(parsed, 0), unchangedBefore(parsed, 1)]).toEqual([39, 47])
  })

  it("pairs removed lines with the added ones that replace them, side by side", () => {
    const [first] = hunks(patch)
    const paired = pairs(first?.lines ?? []).map(({ left, right }) => [left?.text ?? null, right?.text ?? null])
    expect(paired).toEqual([
      ["    pub fn new() -> Self {", "    pub fn new() -> Self {"],
      ["        let cfg = load();", "        let path = here();"],
      [null, "        let cfg = load(path);"],
      ["    }", "    }"],
    ])
  })

  it("names a file inside the turn's folder by its path from there", () => {
    expect(shownPath("/repo/src/app.rs", "/repo")).toBe("src/app.rs")
    expect(shownPath("/elsewhere/a.rs", "/repo")).toBe("/elsewhere/a.rs")
  })
})
