// @vitest-environment jsdom
import { describe, expect, it } from "vitest"
import { kept } from "../src/renderer/panelsKept.ts"

describe("what panels keep across a restart", () => {
  it("is saved where a restart of Mozaic leaves it, not only for the window's session", () => {
    kept.remember("terminal:1", { scrolls: { stream: { top: -300, left: 0 } } })
    kept.flush()
    const saved = JSON.parse(localStorage.getItem("mozaic-panel-memory") ?? "{}")
    expect(saved["terminal:1"].scrolls.stream.top).toBe(-300)
    expect(sessionStorage.getItem("mozaic-panel-memory")).toBeNull()
  })
})
