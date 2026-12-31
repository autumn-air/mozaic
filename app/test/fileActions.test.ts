import { describe, expect, it, vi } from "vitest"
import { fileChoices, movedPaths, panelsInside, parentOf, stemLength } from "../src/renderer/fileActions.ts"

const does = () => ({ copy: vi.fn(), reveal: vi.fn(), newFile: vi.fn(), newFolder: vi.fn() })

const labels = (choices: ReturnType<typeof fileChoices>) =>
  choices.map((choice) => ("label" in choice ? choice.label : ""))

describe("Files' row actions", () => {
  it("offers copy, reveal, new, rename and trash in the order drawn", () => {
    const choices = fileChoices({ ...does(), rename: vi.fn(), trash: vi.fn() })
    expect(labels(choices)).toEqual([
      "Copy path",
      "Reveal in Finder",
      "New file…",
      "New folder…",
      "Rename…",
      "Move to Trash",
    ])
  })

  it("offers no rename or trash for a folder that can't move", () => {
    expect(labels(fileChoices(does()))).toEqual(["Copy path", "Reveal in Finder", "New file…", "New folder…"])
  })

  it("finds the panels showing a renamed file or anything inside a renamed folder", () => {
    const keys = new Map([
      ["panel:a", "/repo/src/a.ts"],
      ["panel:b", "/repo/src"],
      ["panel:c", "/repo/src-old/a.ts"],
    ])
    expect(panelsInside(keys, "/repo/src")).toEqual(["panel:a", "panel:b"])
  })

  it("moves open folders along with a renamed one", () => {
    const folding = { opened: ["/repo/src", "/repo/src/deep", "/repo/src-old"], closed: ["/repo"] }
    expect(movedPaths(folding, "/repo/src", "/repo/lib")).toEqual({
      opened: ["/repo/lib", "/repo/lib/deep", "/repo/src-old"],
      closed: ["/repo"],
    })
  })

  it("selects a file's name up to its extension, and all of a folder's or a dotfile's", () => {
    expect(stemLength("checkout.test.ts", false)).toBe(13)
    expect(stemLength("v1.2", true)).toBe(4)
    expect(stemLength(".env", false)).toBe(4)
    expect(parentOf("/repo/src/a.ts")).toBe("/repo/src")
    expect(parentOf("/a")).toBe("/")
  })
})
