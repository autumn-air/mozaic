import { describe, expect, it } from "vitest"
import { stylesheet } from "../scripts/stylesheet.ts"

const lines = stylesheet().split("\n")

const using = (name: string) => lines.filter((line) => line.includes(`var(--${name})`))

describe("one name for each colour", () => {
  it("says a status as ok, warn, or bad, never as green, yellow, or red", () => {
    expect(using("green").filter((line) => !line.includes("--syntax-"))).toEqual([])
    expect(using("red").filter((line) => !line.includes("--syntax-"))).toEqual([])
    expect(using("yellow").filter((line) => !/color-mix|--syntax-/.test(line))).toEqual([])
  })

  it("says the surface behind a group once, as surface-sunken", () => {
    expect(lines.filter((line) => line.includes("--group-strong"))).toEqual([])
  })

  it("draws added and removed code in the diff colours", () => {
    expect(lines).toContain("  --syntax-inserted: var(--diff-added);")
    expect(lines).toContain("  --syntax-deleted: var(--diff-removed);")
  })
})
