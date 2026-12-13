import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { QUIET_MS, saver } from "../src/renderer/saver.ts"

describe("a field that keeps itself", () => {
  beforeEach(() => vi.useFakeTimers())
  afterEach(() => vi.useRealTimers())

  it("sends what was typed once typing has stopped for a moment, and only the last of a burst", () => {
    const send = vi.fn(async () => true)
    const field = saver("", send)
    field.typed("a")
    vi.advanceTimersByTime(QUIET_MS - 1)
    field.typed("ab")
    vi.advanceTimersByTime(QUIET_MS - 1)
    expect(send).not.toHaveBeenCalled()
    vi.advanceTimersByTime(1)
    expect(send).toHaveBeenCalledOnce()
    expect(send).toHaveBeenCalledWith("ab")
  })

  it("sends at once when flushed, so a note typed just before leaving still goes", () => {
    const send = vi.fn(async () => true)
    const field = saver("", send)
    field.typed("quick")
    field.flush()
    expect(send).toHaveBeenCalledWith("quick")
    vi.advanceTimersByTime(QUIET_MS * 2)
    expect(send).toHaveBeenCalledOnce()
  })

  it("sends nothing for what is already kept, and sends again when a send was refused", async () => {
    const send = vi.fn(async () => false)
    const field = saver("kept", send)
    field.typed("kept")
    field.flush()
    expect(send).not.toHaveBeenCalled()
    field.typed("more")
    field.flush()
    await Promise.resolve()
    field.flush()
    expect(send).toHaveBeenCalledTimes(2)
  })
})
