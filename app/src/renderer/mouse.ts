import type { Button } from "../generated/mozaic_window.ts"
import type { MouseMode } from "./frame.ts"

const BUTTONS: readonly Button[] = ["left", "middle", "right"]
const DOM_DELTA_LINE = 1
const STEPS = new Map([
  [3, "data-back"],
  [4, "data-forward"],
])
const STEPPING = '[data-panel], aside, [role="dialog"]'

export const buttonOf = (index: number): Button | undefined => BUTTONS[index]

export const steppedBy = (target: EventTarget | null, button: number): HTMLElement | null => {
  const step = STEPS.get(button)
  if (step === undefined || !(target instanceof Element)) return null
  return target.closest(STEPPING)?.querySelector<HTMLElement>(`[${step}]:not(:disabled)`) ?? null
}

export const clicksForApp = (mouse: MouseMode, shift: boolean) => mouse !== "off" && !shift

export const wheelForApp = (mouse: MouseMode, altScreen: boolean, shift: boolean) =>
  !shift && (mouse !== "off" || altScreen)

export const motionForApp = (mouse: MouseMode, held: boolean) => mouse === "motion" || (mouse === "drag" && held)

export class WheelSteps {
  private rest = 0

  constructor(private readonly lineHeight: number) {}

  take(deltaY: number, deltaMode: number): Button[] {
    this.rest += deltaMode === DOM_DELTA_LINE ? deltaY * this.lineHeight : deltaY
    const steps = Math.trunc(this.rest / this.lineHeight)
    this.rest -= steps * this.lineHeight
    return Array.from({ length: Math.abs(steps) }, () => (steps < 0 ? "wheelUp" : "wheelDown"))
  }
}
