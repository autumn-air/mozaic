import type { Point } from "./canvas.ts"

export type Pressed = { readonly pointerId: number; readonly clientX: number; readonly clientY: number }

export const still = (by: Point) => by.x === 0 && by.y === 0

export const drag = (
  target: HTMLElement,
  pressed: Pressed,
  move: (by: Point, at: Point) => void,
  done: (by: Point, at: Point) => void,
  cancelled: () => void = () => {},
) => {
  const start = { x: pressed.clientX, y: pressed.clientY }
  const by = (moving: globalThis.PointerEvent) => ({ x: moving.clientX - start.x, y: moving.clientY - start.y })
  const at = (moving: globalThis.PointerEvent) => ({ x: moving.clientX, y: moving.clientY })
  const onMove = (moving: globalThis.PointerEvent) => move(by(moving), at(moving))
  const stop = () => {
    target.removeEventListener("pointermove", onMove)
    target.removeEventListener("pointerup", onUp)
    target.removeEventListener("pointercancel", onCancel)
  }
  const onUp = (released: globalThis.PointerEvent) => {
    stop()
    done(by(released), at(released))
  }
  const onCancel = () => {
    stop()
    cancelled()
  }
  target.setPointerCapture(pressed.pointerId)
  target.addEventListener("pointermove", onMove)
  target.addEventListener("pointerup", onUp)
  target.addEventListener("pointercancel", onCancel)
}
