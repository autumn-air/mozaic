import { describe, expect, test } from "vitest"
import type { Signal } from "../src/generated/mozaic_attention.ts"
import { seenSignal } from "../src/renderer/seenSignals.ts"

const signal = (source: string, key: string): Signal => ({
  source,
  key,
  severity: "warn",
  title: key,
  detail: null,
  panel: null,
  workspace: null,
  actions: [],
  raisedAt: 1n,
})

describe("the Inbox line a panel in front has seen", () => {
  const signals = [
    signal("mozaic:sketch", "/a.sketch.json"),
    signal("mozaic:sketch", "/b.sketch.json"),
    signal("mozaic:terminal", "/a.sketch.json"),
  ]

  test("is the sketch's own waiting line, found by the file the sketch shows", () => {
    expect(seenSignal("mozaic:sketch", "/a.sketch.json", signals)).toEqual({
      source: "mozaic:sketch",
      key: "/a.sketch.json",
    })
  })

  test("is nothing for a sketch with no line, or a panel that is not a sketch", () => {
    expect(seenSignal("mozaic:sketch", "/c.sketch.json", signals)).toBeNull()
    expect(seenSignal("mozaic:terminal", "/a.sketch.json", signals)).toBeNull()
    expect(seenSignal("mozaic:sketch", undefined, signals)).toBeNull()
    expect(seenSignal(undefined, "/a.sketch.json", signals)).toBeNull()
  })

  test("leaves another source's line with the same key alone", () => {
    expect(seenSignal("mozaic:sketch", "/a.sketch.json", signals.slice(2))).toBeNull()
  })
})
