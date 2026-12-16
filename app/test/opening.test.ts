import { describe, expect, it } from "vitest"
import { DEFAULT_OPENING, howOpens, openedHow, otherKey, otherWay } from "../src/renderer/opening.ts"

describe("how a panel opens", () => {
  it("opens the way each kind was picked, as her picks left them", () => {
    expect(DEFAULT_OPENING).toEqual({
      files: "replace",
      definitions: "peek",
      references: "peek",
      sketches: "beside",
      webPages: "beside",
    })
  })

  it("opens beside on a modifier click when the choice is not beside", () => {
    expect(otherWay("replace")).toBe("beside")
    expect(otherWay("peek")).toBe("beside")
  })

  it("replaces on a modifier click when the choice is beside", () => {
    expect(otherWay("beside")).toBe("replace")
  })

  it("leaves the choice alone without the modifier", () => {
    expect(howOpens("peek", false)).toBe("peek")
    expect(openedHow(DEFAULT_OPENING, "definitions", true)).toBe("beside")
    expect(openedHow(DEFAULT_OPENING, "webPages", true)).toBe("replace")
  })

  it("uses cmd-option for definitions, which cmd-click already asks for", () => {
    expect(otherKey({ metaKey: true, altKey: false }, "definitions")).toBe(false)
    expect(otherKey({ metaKey: true, altKey: true }, "definitions")).toBe(true)
    expect(otherKey({ metaKey: true, altKey: false }, "files")).toBe(true)
  })
})
