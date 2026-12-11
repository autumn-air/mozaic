import { describe, expect, it } from "vitest"
import { keyedPairs, lineOf, pairOf, withoutPair, withPair } from "../src/renderer/nameValue.ts"

const LINES = [
  "typescript = typescript-language-server --stdio ; roots = tsconfig.json, package.json",
  "rust = rust-analyzer",
]

describe("a name = value line", () => {
  it("splits at its first =, so the value may hold more", () => {
    expect(pairOf(LINES[0] ?? "")).toEqual({
      name: "typescript",
      value: "typescript-language-server --stdio ; roots = tsconfig.json, package.json",
    })
  })

  it("is all name when it has no =", () => {
    expect(pairOf("  .py, .pyi  ")).toEqual({ name: ".py, .pyi", value: "" })
  })

  it("is written back with one space either side of =", () => {
    expect(lineOf({ name: " rust ", value: " rust-analyzer " })).toBe("rust = rust-analyzer")
  })
})

describe("a name = value list", () => {
  it("changes one row in its place", () => {
    expect(withPair(LINES, 1, { name: "rust", value: "rust-analyzer --log" })).toEqual([
      LINES[0],
      "rust = rust-analyzer --log",
    ])
  })

  it("adds a row at the end", () => {
    expect(withPair(LINES, 2, { name: "csharp", value: "csharp-ls" })).toEqual([...LINES, "csharp = csharp-ls"])
  })

  it("leaves out a row", () => {
    expect(withoutPair(LINES, 0)).toEqual([LINES[1]])
  })
})

describe("a name = value table's rows", () => {
  it("are keyed by name, counting repeats, so a value's edit keeps its row", () => {
    const rows = keyedPairs(["rust = a", "go = b", "rust = c"])
    expect(rows.map((row) => row.key)).toEqual(["rust:0", "go:0", "rust:1"])
    expect(keyedPairs(["rust = changed", "go = b", "rust = c"])[0]?.key).toBe("rust:0")
  })
})
