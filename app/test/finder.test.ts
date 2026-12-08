import { describe, expect, it } from "vitest"
import { finding, pathOf, SHOWN } from "../src/renderer/finder.ts"

const files = ["README.md", "app/src/renderer/canvas.ts", "app/src/renderer/Canvas.tsx", "app/test/canvas.test.ts"].map(
  (file) => ({ folder: "/repo", file }),
)

const found = (query: string) => finding(files, query).map(({ file }) => file)

describe("the file finder", () => {
  it("lists files whose name starts with what you typed first, then names and paths holding it", () => {
    expect(found("canvas")).toEqual([
      "app/test/canvas.test.ts",
      "app/src/renderer/canvas.ts",
      "app/src/renderer/Canvas.tsx",
    ])
    expect(found("test")).toEqual(["app/test/canvas.test.ts"])
    expect(found("vas.ts")).toEqual([
      "app/src/renderer/canvas.ts",
      "app/src/renderer/Canvas.tsx",
      "app/test/canvas.test.ts",
    ])
    expect(found("renderer/can")).toEqual(["app/src/renderer/canvas.ts", "app/src/renderer/Canvas.tsx"])
  })

  it("finds letters typed in order with others between them, whatever their case and spacing", () => {
    expect(found("rdme")).toEqual(["README.md"])
    expect(found("app cvs tsx")).toEqual(["app/src/renderer/Canvas.tsx"])
    expect(found("zzz")).toEqual([])
  })

  it("shows the first files before you type, and no more than fit", () => {
    expect(found("  ")).toEqual(files.map(({ file }) => file))
    const many = Array.from({ length: SHOWN + 20 }, (_, at) => ({ folder: "/repo", file: `src/file${at}.ts` }))
    expect(finding(many, "")).toHaveLength(SHOWN)
    expect(finding(many, "file")).toHaveLength(SHOWN)
  })

  it("opens a file at its path under its folder", () => {
    expect(pathOf({ folder: "/repo", file: "app/test/canvas.test.ts" })).toBe("/repo/app/test/canvas.test.ts")
    expect(pathOf({ folder: "/repo/", file: "README.md" })).toBe("/repo/README.md")
  })
})
