import type { Point } from "./canvas.ts"

export type Pressed = { readonly pointerId: number; readonly clientX: number; readonly clientY: number }

export const still = (by: Point) => by.x === 0 && by.y === 0

export const drag = (
  target: HTMLElement,
  pressed: Pressed,
  move: (by: Point, at: Point, event: globalThis.PointerEvent) => void,
  done: (by: Point, at: Point, event: globalThis.PointerEvent) => void,
  cancelled: () => void = () => {},
) => {
  const start = { x: pressed.clientX, y: pressed.clientY }
  const by = (moving: globalThis.PointerEvent) => ({ x: moving.clientX - start.x, y: moving.clientY - start.y })
  const at = (moving: globalThis.PointerEvent) => ({ x: moving.clientX, y: moving.clientY })
  const onMove = (moving: globalThis.PointerEvent) => {
    if (moving.buttons === 0) onUp(moving)
    else move(by(moving), at(moving), moving)
  }
  const ours = (event: Event) => {
    const { pointerId } = event as Partial<globalThis.PointerEvent>
    return pointerId === undefined || pointerId === pressed.pointerId
  }
  const stop = () => {
    window.removeEventListener("pointerup", onUp)
    window.removeEventListener("pointercancel", onCancelled)
    document.removeEventListener("lostpointercapture", onCancelled)
    target.removeEventListener("pointermove", onMove)
    target.removeEventListener("lostpointercapture", onCancel)
    target.removeEventListener("pointerup", onUp)
    target.removeEventListener("pointercancel", onCancel)
  }
  const onUp = (released: globalThis.PointerEvent) => {
    if (!ours(released)) return
    stop()
    done(by(released), at(released), released)
  }
  const onCancel = () => {
    stop()
    cancelled()
  }
  const onCancelled = (event: Event) => {
    if (ours(event)) onCancel()
  }
  target.setPointerCapture(pressed.pointerId)
  target.addEventListener("pointermove", onMove)
  target.addEventListener("pointerup", onUp)
  target.addEventListener("pointercancel", onCancel)
  target.addEventListener("lostpointercapture", onCancel)
  window.addEventListener("pointerup", onUp)
  window.addEventListener("pointercancel", onCancelled)
  document.addEventListener("lostpointercapture", onCancelled)
}
