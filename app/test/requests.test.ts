import { describe, expect, it } from "vitest"
import { argued } from "../src/renderer/requests.ts"

describe("a request's payload", () => {
  it("carries an editor's arguments beside its own, or only its own without any", () => {
    expect(JSON.parse(argued(JSON.stringify({ folder: "/me/git" }), "{}"))).toEqual({ folder: "/me/git" })
    expect(JSON.parse(argued(JSON.stringify({ folder: "/me/git" }), JSON.stringify({ base: null })))).toEqual({
      folder: "/me/git",
      base: null,
    })
    expect(argued(null, "{}")).toBe("{}")
  })
})
