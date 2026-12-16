// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { isRestoring, keepScroll } from "../src/renderer/keptScroll.ts"
import { kept } from "../src/renderer/panelsKept.ts"

const VIEW = 100

const scroller = (height: { now: number }) => {
  const el = document.createElement("div")
  let top = 0
  Object.defineProperty(el, "clientHeight", { value: VIEW })
  Object.defineProperty(el, "scrollHeight", { get: () => height.now })
  Object.defineProperty(el, "scrollTop", {
    get: () => top,
    set: (value: number) => {
      top = Math.max(0, Math.min(value, height.now - VIEW))
    },
  })
  document.body.append(el)
  return el
}

beforeEach(() => {
  vi.useFakeTimers()
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
    },
  )
})

afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

describe("a scroller that gets its place back", () => {
  it("goes on trying while the list is still too short, and stops once it is there", async () => {
    kept.remember("deep", { scrolls: { list: { top: 1000, left: 0 } } })
    const height = { now: 300 }
    const el = scroller(height)
    const stop = keepScroll("deep", "list", el)
    await vi.advanceTimersByTimeAsync(1500)
    expect(el.scrollTop).toBe(200)
    expect(isRestoring(el)).toBe(true)
    height.now = 1500
    el.append(document.createElement("p"))
    await vi.advanceTimersByTimeAsync(100)
    expect(el.scrollTop).toBe(1000)
    await vi.advanceTimersByTimeAsync(1500)
    expect(isRestoring(el)).toBe(false)
    stop()
  })

  it("gives up after a while when the list never gets long enough", () => {
    kept.remember("short", { scrolls: { list: { top: 1000, left: 0 } } })
    const el = scroller({ now: 300 })
    const stop = keepScroll("short", "list", el)
    vi.advanceTimersByTime(11_000)
    expect(isRestoring(el)).toBe(false)
    stop()
  })
})
