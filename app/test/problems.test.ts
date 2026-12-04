import { describe, expect, it } from "vitest"
import { codeSpans, firstLine, homeless, problemOf } from "../src/renderer/problems.ts"

describe("problems from the daemon", () => {
  it("shows errors that belong to no request, and leaves a request's own errors to it", () => {
    expect(problemOf({ _tag: "error", id: null, reason: "settings.toml won't parse" }, "terminal:a")).toBe(
      "settings.toml won't parse",
    )
    expect(problemOf({ _tag: "error", id: 3, reason: "no terminal" }, "terminal:a")).toBeUndefined()
  })

  it("shows notices for this stream or for none, and says when a fold or reactor stopped", () => {
    const notice = { _tag: "notice", pkg: "mozaic:terminal", reason: "ran out of fuel", failed: true } as const
    expect(problemOf({ ...notice, strm: "terminal:a" }, "terminal:a")).toBe("mozaic:terminal stopped: ran out of fuel")
    expect(problemOf({ ...notice, strm: null, failed: false }, "terminal:a")).toBe("mozaic:terminal: ran out of fuel")
    expect(problemOf({ ...notice, strm: "terminal:b" }, "terminal:a")).toBeUndefined()
    expect(problemOf({ _tag: "answer", id: 1, answer: "[]" }, "terminal:a")).toBeUndefined()
  })

  it("splits a long problem into its headline and the rest", () => {
    expect(firstLine("reading settings.toml: TOML parse error\n  |\n1 | memory =")).toEqual({
      first: "reading settings.toml: TOML parse error",
      rest: "  |\n1 | memory =",
    })
    expect(firstLine("one line")).toEqual({ first: "one line", rest: "" })
  })

  it("shortens the home folder", () => {
    expect(homeless("reading /Users/a/.config/mozaic/settings.toml", "/Users/a")).toBe(
      "reading ~/.config/mozaic/settings.toml",
    )
    expect(homeless("reading /Users/ab/x", "/Users/a")).toBe("reading /Users/ab/x")
  })
})

describe("a problem's words", () => {
  it("show what's in backticks as code and the rest as text", () => {
    expect(codeSpans("`Bad Name` isn't a name: use `pr-watch`").map(({ code, text }) => [code, text])).toEqual([
      [true, "Bad Name"],
      [false, " isn't a name: use "],
      [true, "pr-watch"],
    ])
    expect(codeSpans("no code ` here").map(({ code }) => code)).toEqual([false])
    expect(codeSpans("``")).toEqual([{ code: false, text: "``", from: 0 }])
  })
})
