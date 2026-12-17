// @vitest-environment jsdom
import { describe, expect, it, vi } from "vitest"
import { drag } from "../src/renderer/dragging.ts"

const moveEvent = (type: string, clientX: number, clientY: number, buttons: number) =>
  Object.assign(new MouseEvent(type, { clientX, clientY, buttons, bubbles: true }), { pointerId: 1 })

const held = () => {
  const target = document.createElement("div")
  target.setPointerCapture = () => {}
  const moved = vi.fn()
  const done = vi.fn()
  const cancelled = vi.fn()
  drag(target, { pointerId: 1, clientX: 10, clientY: 10 }, moved, done, cancelled)
  return { target, moved, done, cancelled }
}

describe("a drag", () => {
  it("follows the pointer while the button is held and ends on release", () => {
    const { target, moved, done } = held()
    target.dispatchEvent(moveEvent("pointermove", 15, 12, 1))
    expect(moved).toHaveBeenCalledWith({ x: 5, y: 2 }, { x: 15, y: 12 }, expect.anything())
    target.dispatchEvent(moveEvent("pointerup", 20, 12, 0))
    expect(done).toHaveBeenCalledWith({ x: 10, y: 2 }, { x: 20, y: 12 }, expect.anything())
  })

  it("ends when a move arrives with no button held, because the release was missed", () => {
    const { target, moved, done } = held()
    target.dispatchEvent(moveEvent("pointermove", 15, 12, 0))
    expect(done).toHaveBeenCalledWith({ x: 5, y: 2 }, { x: 15, y: 12 }, expect.anything())
    target.dispatchEvent(moveEvent("pointermove", 90, 90, 0))
    expect(moved).not.toHaveBeenCalled()
    expect(done).toHaveBeenCalledTimes(1)
  })

  it("is cancelled when the pointer capture is lost", () => {
    const { target, cancelled } = held()
    target.dispatchEvent(new Event("lostpointercapture"))
    expect(cancelled).toHaveBeenCalledTimes(1)
  })

  it("ends on release even when its element was removed mid-drag", () => {
    const { target, done } = held()
    document.body.append(target)
    target.remove()
    document.dispatchEvent(moveEvent("pointerup", 20, 12, 0))
    expect(done).toHaveBeenCalledTimes(1)
  })

  it("is cancelled by the document's lostpointercapture when its element was removed", () => {
    const { target, cancelled } = held()
    document.body.append(target)
    target.remove()
    document.dispatchEvent(new Event("lostpointercapture"))
    expect(cancelled).toHaveBeenCalledTimes(1)
  })

  it("is cancelled by a pointercancel that reaches the window", () => {
    const { cancelled } = held()
    window.dispatchEvent(new Event("pointercancel"))
    expect(cancelled).toHaveBeenCalledTimes(1)
  })

  it("ends once however many routes report the end", () => {
    const { target, done, cancelled } = held()
    document.body.append(target)
    target.dispatchEvent(moveEvent("pointerup", 20, 12, 0))
    document.dispatchEvent(moveEvent("pointerup", 20, 12, 0))
    window.dispatchEvent(new Event("pointercancel"))
    expect(done).toHaveBeenCalledTimes(1)
    expect(cancelled).not.toHaveBeenCalled()
  })
})
