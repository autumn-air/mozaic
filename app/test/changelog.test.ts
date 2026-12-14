import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import { changelogText } from "../../scripts/changelog.ts"
import { FEATURES, type Feature } from "../src/renderer/features.ts"

const root = fileURLToPath(new URL("../..", import.meta.url))

const feature = (id: string, date: string): Feature => ({
  key: id,
  id,
  date,
  area: "Mozaic",
  title: `Title ${id}`,
  how: `How ${id}.`,
})

describe("the changelog", () => {
  it("lists days newest first, and each day's entries in the order given", () => {
    const text = changelogText([feature("a", "2026-11-12"), feature("b", "2026-12-01"), feature("c", "2026-11-12")])
    const days = text.split("\n").filter((line) => line.startsWith("## "))
    expect(days).toEqual(["## 2026-12-01", "## 2026-11-12"])
    expect(text.indexOf("Title a")).toBeLessThan(text.indexOf("Title c"))
  })

  it("names each entry's title and how to try it", () => {
    expect(changelogText([feature("a", "2026-11-12")])).toContain("- **Title a**: How a.")
  })

  it("is the one committed, generated from What's new", () => {
    expect(readFileSync(`${root}CHANGELOG.md`, "utf8")).toBe(changelogText(FEATURES))
  })
})
