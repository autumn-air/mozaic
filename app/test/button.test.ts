// @vitest-environment jsdom
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { act, createElement, createRef, type ReactElement } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it, vi } from "vitest"
import { Button } from "../src/renderer/kit/Button.tsx"

const roots: Root[] = []

afterEach(() => {
  for (const root of roots.splice(0)) act(() => root.unmount())
})

const drawn = (element: ReactElement) => {
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
  const host = document.createElement("div")
  const root = createRoot(host)
  roots.push(root)
  act(() => root.render(element))
  const found = host.querySelector("button")
  if (!found) throw new Error("no button drawn")
  return found
}

const button = (props: Parameters<typeof Button>[0], label?: string) => createElement(Button, props, label)

const icon = createElement("svg", { "data-icon": "test" })

describe("a button", () => {
  it("is a secondary, regular button that never submits a form, unless it says otherwise", () => {
    const shown = drawn(button({}, "Save"))
    expect(shown.type).toBe("button")
    expect(shown.className).toBe("kit-button secondary regular")
    expect(shown.textContent).toBe("Save")
  })

  it("takes its emphasis and size as classes, and keeps a place's own class after them", () => {
    expect(drawn(button({ emphasis: "primary" }, "Go")).className).toBe("kit-button primary regular")
    expect(drawn(button({ emphasis: "quiet", size: "small" }, "Go")).className).toBe("kit-button quiet small")
    expect(drawn(button({ emphasis: "danger", size: "small", className: "choice-pick" }, "Go")).className).toBe(
      "kit-button danger small choice-pick",
    )
  })

  it("draws its icon before its label, hidden from screen readers", () => {
    const shown = drawn(button({ icon }, "Fit"))
    const drawnIcon = shown.firstElementChild
    expect(drawnIcon?.className).toBe("kit-button-icon")
    expect(drawnIcon?.getAttribute("aria-hidden")).toBe("true")
    expect(drawnIcon?.querySelector("svg[data-icon=test]")).not.toBeNull()
    expect(shown.className).toBe("kit-button secondary regular")
    expect(shown.textContent).toBe("Fit")
  })

  it("is square when it has an icon and no label, named by its aria-label", () => {
    const shown = drawn(button({ emphasis: "quiet", size: "small", icon, "aria-label": "Next" }))
    expect(shown.className).toBe("kit-button quiet small icon-only")
    expect(shown.getAttribute("aria-label")).toBe("Next")
  })

  it("passes its ref, state, and handlers to the button", () => {
    const ref = createRef<HTMLButtonElement>()
    const onClick = vi.fn()
    const pressed = drawn(button({ ref, disabled: true, "aria-pressed": true, title: "Hidden files", onClick }, "Show"))
    expect(ref.current).toBe(pressed)
    expect(pressed.disabled).toBe(true)
    expect(pressed.getAttribute("aria-pressed")).toBe("true")
    expect(pressed.getAttribute("data-tip")).toBe("Hidden files")
    expect(pressed.title).toBe("")
    const live = drawn(button({ onClick }, "Show"))
    act(() => live.click())
    expect(onClick).toHaveBeenCalledTimes(1)
  })
})

describe("the button's styles", () => {
  const styles = (name: string) => readFileSync(join(import.meta.dirname, "../src/renderer/styles", name), "utf8")
  const css = styles("kit/button.css")
  const base = styles("base.css")

  it("have one rule for each emphasis and size, on the control heights", () => {
    for (const emphasis of ["primary", "quiet", "danger"]) expect(css).toContain(`.kit-button.${emphasis} {`)
    expect(css).toMatch(/\.kit-button\.regular \{[^}]*min-height: var\(--control\);/)
    expect(css).toMatch(/\.kit-button\.small \{[^}]*min-height: var\(--control-sm\);/)
  })

  it("replace the old .btn styles, which are gone from base.css", () => {
    expect(base).not.toMatch(/\.btn\b/)
  })
})
