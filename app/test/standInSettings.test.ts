// @vitest-environment jsdom
import { act, createElement } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it } from "vitest"
import { StandInSettings } from "../src/renderer/StandInSettings.tsx"
import type { StandIns } from "../src/renderer/standIns.ts"

const roots: Root[] = []

afterEach(() => {
  for (const root of roots.splice(0)) act(() => root.unmount())
})

const row = (label: string, kind: string | null, value: string | null, options: string[] = []) => ({
  label,
  detail: `${label} detail`,
  value,
  kind,
  options,
})

const polling: StandIns = {
  path: "/s/ports.sketch.json",
  title: "Port chips · Prototype",
  palette: [],
  selection: [],
  settings: [
    row("Watch ports", "toggle", "true"),
    row("Poll every", "number", "5"),
    row("Show as", "choice", "list", ["chips", "list"]),
    row("Name", "text", "web"),
    row("Plain", null, "as written"),
  ],
}

const draw = () => {
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
  const host = document.createElement("div")
  const root = createRoot(host)
  roots.push(root)
  act(() => root.render(createElement(StandInSettings, { standIns: polling })))
  return host
}

describe("a prototype's settings tab", () => {
  it("draws each setting as its own kind of control, switched off, showing the value", () => {
    const host = draw()
    const toggle = host.querySelector<HTMLButtonElement>("button[role='switch']")
    expect(toggle?.disabled).toBe(true)
    expect(toggle?.getAttribute("aria-checked")).toBe("true")
    const number = host.querySelector<HTMLInputElement>("input[type='number']")
    expect(number?.disabled).toBe(true)
    expect(number?.value).toBe("5")
    const choice = [...host.querySelectorAll<HTMLButtonElement>("button")].find((each) =>
      each.textContent?.startsWith("list"),
    )
    expect(choice?.disabled).toBe(true)
    const text = host.querySelector<HTMLInputElement>("input[type='text']")
    expect(text?.disabled).toBe(true)
    expect(text?.value).toBe("web")
  })

  it("draws a setting with no kind as the words, and none of them can be pressed", () => {
    const host = draw()
    expect(host.querySelector(".stand-in-value")?.textContent).toBe("as written")
    for (const control of host.querySelectorAll<HTMLButtonElement | HTMLInputElement>("button, input")) {
      expect(control.disabled).toBe(true)
    }
  })
})
