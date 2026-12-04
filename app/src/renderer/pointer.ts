import type { Button, Mods, MouseAction } from "../generated/mozaic_window.ts"
import type { Grid } from "./grid.ts"
import { buttonOf, clicksForApp, motionForApp, WheelSteps, wheelForApp } from "./mouse.ts"
import type { Point } from "./selection.ts"

export type Report = (action: MouseAction, point: Point, mods: Mods) => void

const modsOf = (event: MouseEvent): Mods => ({ shift: event.shiftKey, alt: event.altKey, ctrl: event.ctrlKey })

export const pointer = (view: HTMLCanvasElement, area: HTMLElement, grid: Grid, lineHeight: number, report: Report) => {
  const steps = new WheelSteps(lineHeight)
  let held: Button | undefined
  let reported: string | undefined
  const at = (event: MouseEvent) => grid.pointAt(event.clientX, event.clientY)

  const onPress = (event: MouseEvent) => {
    const button = buttonOf(event.button)
    if (button && clicksForApp(grid.screen.mouse, event.shiftKey)) {
      event.preventDefault()
      held = button
      report({ _tag: "press", value: button }, at(event), modsOf(event))
      return
    }
    if (event.button === 0) grid.press(at(event), event.detail)
  }

  const onMove = (event: MouseEvent) => {
    const toApp = held !== undefined || (grid.screen.mouse !== "off" && event.target === view)
    if (!toApp) {
      if (event.buttons & 1) grid.drag(at(event))
      return
    }
    if (!motionForApp(grid.screen.mouse, held !== undefined)) return
    const point = at(event)
    const cell = `${point.line}:${point.column}`
    if (cell === reported) return
    reported = cell
    report({ _tag: "motion", value: held ?? null }, point, modsOf(event))
  }

  const onRelease = (event: MouseEvent) => {
    if (held === undefined) {
      grid.release()
      return
    }
    report({ _tag: "release", value: held }, at(event), modsOf(event))
    held = undefined
  }

  const onPressElsewhere = (event: MouseEvent) => {
    if (event.target !== view) grid.clear()
  }

  const onWheel = (event: WheelEvent) => {
    if (!wheelForApp(grid.screen.mouse, grid.screen.altScreen, event.shiftKey)) return
    event.preventDefault()
    for (const button of steps.take(event.deltaY, event.deltaMode)) {
      report({ _tag: "press", value: button }, at(event), modsOf(event))
    }
  }

  view.addEventListener("mousedown", onPress)
  area.addEventListener("wheel", onWheel, { passive: false })
  addEventListener("mousemove", onMove)
  addEventListener("mouseup", onRelease)
  addEventListener("mousedown", onPressElsewhere)
  return () => {
    view.removeEventListener("mousedown", onPress)
    area.removeEventListener("wheel", onWheel)
    removeEventListener("mousemove", onMove)
    removeEventListener("mouseup", onRelease)
    removeEventListener("mousedown", onPressElsewhere)
  }
}
