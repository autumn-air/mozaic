// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it } from "vitest"
import { Stepper } from "../src/renderer/kit/Stepper.tsx"
import { atEnd, type Bounds, stepped, typedNumber, within } from "../src/renderer/kit/steps.ts"

const roots: Root[] = []

afterEach(() => {
  for (const root of roots.splice(0)) act(() => root.unmount())
  document.body.innerHTML = ""
})

const bounds = (min: number | null, max: number | null, step = 1): Bounds => ({ min, max, step })

describe("a stepper's steps", () => {
  it("move by the step to its next multiple, so an odd value lands back on the steps", () => {
    expect(stepped(bounds(null, null, 5), 13, 1)).toBe(15)
    expect(stepped(bounds(null, null, 5), 13, -1)).toBe(10)
    expect(stepped(bounds(null, null, 5), 15, 1)).toBe(20)
    expect(stepped(bounds(null, null, 5), 15, -1)).toBe(10)
    expect(stepped(bounds(null, null), 0, -1)).toBe(-1)
  })

  it("stop at the least and the most", () => {
    expect(stepped(bounds(1, 10), 1, -1)).toBe(1)
    expect(stepped(bounds(1, 10), 10, 1)).toBe(10)
    expect(within(bounds(20, 80), 95)).toBe(80)
    expect(atEnd(bounds(1, 10), 1, -1)).toBe(true)
    expect(atEnd(bounds(1, 10), 1, 1)).toBe(false)
    expect(atEnd(bounds(null, null), 0, -1)).toBe(false)
  })

  it("take a typed number rounded and held within its bounds, and nothing else", () => {
    expect(typedNumber(bounds(8, 32), " 14.4 ")).toBe(14)
    expect(typedNumber(bounds(8, 32), "100")).toBe(32)
    expect(typedNumber(bounds(8, 32), "big")).toBeNull()
    expect(typedNumber(bounds(8, 32), "")).toBeNull()
  })
})

const stepper = (value: number, limits: Bounds, onChange: (value: number) => void) => (
  <Stepper label="Font size" value={value} bounds={limits} suffix="px" onChange={onChange} />
)

const mounted = (value: number, limits: Bounds, onChange: (value: number) => void) => {
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  roots.push(root)
  act(() => root.render(stepper(value, limits, onChange)))
  return { host, root }
}

const drawn = (value: number, limits: Bounds, onChange: (value: number) => void) =>
  mounted(value, limits, onChange).host

const typed = (field: HTMLInputElement, text: string) =>
  act(() => {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
    set?.call(field, text)
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })

describe("a stepper", () => {
  it("is a spin button with its value, bounds, and unit, between − and +", () => {
    const host = drawn(13, bounds(8, 32), () => undefined)
    const field = host.querySelector<HTMLInputElement>("[role=spinbutton]")
    expect(field?.getAttribute("aria-label")).toBe("Font size")
    expect(field?.value).toBe("13")
    expect(field?.getAttribute("aria-valuemin")).toBe("8")
    expect(field?.getAttribute("aria-valuemax")).toBe("32")
    expect(host.querySelector(".kit-stepper-suffix")?.textContent).toBe("px")
    expect([...host.querySelectorAll("button")].map((button) => button.getAttribute("aria-label"))).toEqual([
      "Less Font size",
      "More Font size",
    ])
  })

  it("steps from the number it shows, so quick steps add up before their saves come back", () => {
    const saved: number[] = []
    const host = drawn(10, bounds(1, null), (value) => saved.push(value))
    const more = host.querySelectorAll("button")[1]
    for (let again = 0; again < 3; again++) act(() => more?.click())
    expect(saved).toEqual([11, 12, 13])
    expect(host.querySelector<HTMLInputElement>("[role=spinbutton]")?.getAttribute("aria-valuenow")).toBe("13")
  })

  it("saves a step from its buttons and arrow keys, and can't step past its end", () => {
    const saved: number[] = []
    const host = drawn(8, bounds(8, 32), (value) => saved.push(value))
    const [less, more] = host.querySelectorAll("button")
    expect(less?.disabled).toBe(true)
    act(() => more?.click())
    const field = host.querySelector<HTMLInputElement>("[role=spinbutton]")
    act(() => field?.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowUp", bubbles: true })))
    act(() => field?.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true })))
    expect(saved).toEqual([9, 10, 9])
    expect(field?.value).toBe("9")
  })

  it("keeps what you're typing when a save comes back, and takes the saved number once you're done", () => {
    const saved: number[] = []
    const onChange = (value: number) => saved.push(value)
    const { host, root } = mounted(10, bounds(1, null), onChange)
    const field = host.querySelector<HTMLInputElement>("[role=spinbutton]") as HTMLInputElement
    typed(field, "25")
    act(() => root.render(stepper(11, bounds(1, null), onChange)))
    expect(field.value).toBe("25")
    act(() => field.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })))
    expect(saved).toEqual([25])
    act(() => root.render(stepper(25, bounds(1, null), onChange)))
    expect(field.value).toBe("25")
    act(() => root.render(stepper(30, bounds(1, null), onChange)))
    expect(field.value).toBe("30")
  })

  it("saves a typed number on Return, held within its bounds, and puts back what it can't read", () => {
    const saved: number[] = []
    const host = drawn(13, bounds(8, 32), (value) => saved.push(value))
    const field = host.querySelector<HTMLInputElement>("[role=spinbutton]") as HTMLInputElement
    typed(field, "40")
    act(() => field.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })))
    expect(saved).toEqual([32])
    typed(field, "big")
    act(() => field.dispatchEvent(new FocusEvent("focusout", { bubbles: true })))
    expect(field.value).toBe("13")
    expect(saved).toEqual([32])
  })
})
