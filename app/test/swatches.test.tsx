// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it } from "vitest"
import { Swatches, wellValue } from "../src/renderer/kit/Swatches.tsx"

const roots: Root[] = []

afterEach(() => {
  for (const root of roots.splice(0)) act(() => root.unmount())
  document.body.innerHTML = ""
})

const drawn = (value: string, onChange: (value: string) => void) => {
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  roots.push(root)
  act(() =>
    root.render(<Swatches label="Accent" value={value} swatches={["red", "green", "blue"]} onChange={onChange} />),
  )
  return host
}

const buttons = (host: HTMLElement) => [...host.querySelectorAll<HTMLButtonElement>("button")]

describe("a color setting's swatches", () => {
  it("are the theme's palette, each drawn in its color, the chosen one pressed", () => {
    const host = drawn("green", () => undefined)
    expect(host.querySelector("fieldset")?.getAttribute("aria-label")).toBe("Accent")
    expect(buttons(host).map((each) => [each.getAttribute("aria-label"), each.getAttribute("aria-pressed")])).toEqual([
      ["red", "false"],
      ["green", "true"],
      ["blue", "false"],
    ])
    expect(buttons(host)[2]?.style.getPropertyValue("--c")).toBe("var(--blue)")
  })

  it("save a palette name when one is clicked, so the color follows the theme", () => {
    const saved: string[] = []
    const host = drawn("green", (value) => saved.push(value))
    act(() => buttons(host)[0]?.click())
    expect(saved).toEqual(["red"])
  })

  it("end with a color well that saves the color it picks when it closes", () => {
    const saved: string[] = []
    const host = drawn("#8caaee", (value) => saved.push(value))
    const well = host.querySelector<HTMLInputElement>("input[type=color]")
    expect(well?.getAttribute("aria-label")).toBe("Accent: another color")
    expect(well?.value).toBe("#8caaee")
    expect(well?.classList.contains("chosen")).toBe(true)
    expect(buttons(host).some((each) => each.getAttribute("aria-pressed") === "true")).toBe(false)
    act(() => {
      if (!well) return
      well.value = "#112233"
      well.dispatchEvent(new Event("change"))
    })
    expect(saved).toEqual(["#112233"])
  })

  it("start the well from a gray when the color is a palette name", () => {
    expect(wellValue("blue")).toBe("#808080")
    expect(wellValue("#ABCDEF")).toBe("#abcdef")
  })
})
