import { describe, expect, it } from "vitest"
import type { StyledRun } from "../src/generated/mozaic_terminal.ts"
import { duration, logicalLines, readPage, runStyle, stamped, tilde } from "../src/renderer/output.ts"
import { fallbackPalette as frappe } from "../src/renderer/palette.ts"

const run = (text: string, changes: Partial<StyledRun> = {}): StyledRun => ({
  text,
  fg: 256,
  bg: 257,
  flgs: 0,
  cells: text.length,
  ...changes,
})

describe("block output", () => {
  it("reads pages written before styles were named flgs", () => {
    const old = JSON.stringify({ runs: [{ text: "ok", fg: 2, bg: 257, flags: 1, cells: 2 }], wrapped: false })
    const current = JSON.stringify({ runs: [{ text: "ok", fg: 2, bg: 257, flgs: 1, cells: 2 }], wrapped: true })
    const lines = readPage(`${old}\n${current}\n`)
    expect(lines.map((line) => line.runs[0]?.flgs)).toEqual([1, 1])
    expect(lines.map((line) => line.wrapped)).toEqual([false, true])
  })

  it("joins soft-wrapped rows into one line and drops trailing padding", () => {
    const lines = logicalLines([
      { runs: [run("a long li")], wrapped: true },
      { runs: [run("ne   ")], wrapped: false },
      { runs: [run("next"), run("    ")], wrapped: false },
    ])
    expect(lines.map((line) => [line.at, line.runs.map((placed) => placed.text)])).toEqual([
      [0, ["a long li", "ne"]],
      [2, ["next"]],
    ])
    expect(lines[0]?.runs.map((placed) => placed.column)).toEqual([0, 9])
  })

  it("keeps trailing space that has a background or is inverse", () => {
    const [line] = logicalLines([{ runs: [run("ok"), run("  ", { flgs: 1 })], wrapped: false }])
    expect(line?.runs.map((placed) => placed.text)).toEqual(["ok", "  "])
  })

  it("styles a run like the grid does", () => {
    expect(runStyle(frappe, run("x"))).toEqual({})
    expect(runStyle(frappe, run("x", { fg: 1, flgs: 2 | 8 }))).toMatchObject({
      color: frappe.ansi[1],
      fontWeight: 600,
      textDecoration: "underline",
    })
    expect(runStyle(frappe, run("x", { flgs: 1 }))).toMatchObject({
      color: frappe.background,
      background: frappe.foreground,
    })
  })

  it("shortens home and formats durations", () => {
    expect(tilde("/Users/a/src", "/Users/a")).toBe("~/src")
    expect(tilde("/Users/ab", "/Users/a")).toBe("/Users/ab")
    expect([duration(42), duration(1530), duration(125_000)]).toEqual(["42 ms", "1.5 s", "2m 5s"])
  })
})

describe("stream dividers", () => {
  const at = (iso: string) => new Date(iso).getTime()

  it("say when, with the date only on another day", () => {
    const now = new Date("2026-11-06T15:00:00")
    expect(stamped(at("2026-11-06T14:14:00"), now)).toMatch(/^2:14\s?PM$/)
    expect(stamped(at("2026-11-04T09:05:00"), now)).toMatch(/^Nov 4, 9:05\s?AM$/)
  })
})
