import { describe, expect, it } from "vitest"
import { fileContent, SMALLEST_NEW, sizedFor, sketchContent, terminalContent } from "../src/renderer/panelSizing.ts"

const MOST = { w: 720, h: 460 }

describe("a new panel's size", () => {
  it("is exactly the width and height given when fixed, whatever its content", () => {
    expect(sizedFor("fixed", MOST, { w: 400, h: 300 })).toEqual(MOST)
    expect(sizedFor("fixed", MOST, undefined)).toEqual(MOST)
  })

  it("takes the size its content needs when that is under the most", () => {
    expect(sizedFor("fitToContent", MOST, { w: 500, h: 300 })).toEqual({ w: 500, h: 300 })
  })

  it("stops at the width and height given when its content needs more", () => {
    expect(sizedFor("fitToContent", MOST, { w: 2000, h: 5000 })).toEqual(MOST)
    expect(sizedFor("fitToContent", MOST, { w: 500, h: 5000 })).toEqual({ w: 500, h: 460 })
  })

  it("never opens smaller than the least, and never past a most that is smaller still", () => {
    expect(sizedFor("fitToContent", MOST, { w: 40, h: 30 })).toEqual(SMALLEST_NEW)
    expect(sizedFor("fitToContent", { w: 300, h: 150 }, { w: 40, h: 30 })).toEqual({ w: 300, h: 150 })
  })

  it("takes the most when it can't tell what its content needs", () => {
    expect(sizedFor("fitToContent", MOST, undefined)).toEqual(MOST)
  })
})

describe("what a panel's content needs", () => {
  it("grows a file with its lines and its longest line, up to 120 letters wide", () => {
    const short = fileContent("one\ntwo\n")
    const long = fileContent(`${"a".repeat(500)}\n${"line\n".repeat(99)}`)
    expect(fileContent("one\ntwo").h).toBe(short.h)
    expect(long.h).toBeGreaterThan(short.h)
    expect(long.w).toBe(fileContent("a".repeat(120)).w)
    expect(short.w).toBeLessThan(long.w)
  })

  it("grows a sketch with its blocks", () => {
    expect(sketchContent(10).h).toBeGreaterThan(sketchContent(2).h)
  })

  it("gives a terminal room for a usable screen", () => {
    expect(terminalContent().h).toBeGreaterThanOrEqual(480)
  })
})
