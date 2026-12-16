import { describe, expect, it } from "vitest"
import type { Signal } from "../src/generated/mozaic_attention.ts"
import { errorKey, raiseOf, staleErrorKeys } from "../src/renderer/errorInbox.ts"

const signal = (source: string, key: string) => ({ source, key }) as unknown as Signal

describe("the Inbox line an error keeps", () => {
  it("is a bad signal titled with the plain line and the raw message's first line under it", () => {
    expect(JSON.parse(raiseOf("error:a", "Couldn't make the workspace", "boom\nmore", "w1"))).toEqual({
      key: "error:a",
      severity: "bad",
      title: "Couldn't make the workspace",
      detail: "boom",
      workspace: "w1",
      actions: [],
    })
  })

  it("has no detail when the line is the whole message, and no workspace when there is none", () => {
    expect(JSON.parse(raiseOf("error:a", "Oops", "Oops", undefined))).toEqual({
      key: "error:a",
      severity: "bad",
      title: "Oops",
      actions: [],
    })
  })

  it("keeps the same key for the same error and a different one for another", () => {
    expect(errorKey("Oops", "raw")).toBe(errorKey("Oops", "raw"))
    expect(errorKey("Oops", "raw")).not.toBe(errorKey("Oops", "other"))
    expect(errorKey("Oops", "raw").startsWith("error:")).toBe(true)
  })

  it("leaves lines the window raised before it reloaded to be cleared, and nobody else's", () => {
    const signals = [
      signal("mozaic:window", "error:old"),
      signal("mozaic:window", "error:live"),
      signal("mozaic:terminal", "error:other"),
      signal("mozaic:window", "other"),
    ]
    expect(staleErrorKeys(signals, new Set(["error:live"]))).toEqual(["error:old"])
  })
})
