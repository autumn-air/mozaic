// @vitest-environment jsdom

import { Schema } from "effect"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest"
import { SettingChoices } from "../src/generated/mozaic_ui.ts"
import { Combobox } from "../src/renderer/kit/Combobox.tsx"
import { RowControl } from "../src/renderer/SettingControls.tsx"
import type { SettingRow } from "../src/renderer/settingRows.ts"

const roots: Root[] = []

beforeAll(() => {
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  )
})

afterEach(() => {
  for (const root of roots.splice(0)) act(() => root.unmount())
  document.body.innerHTML = ""
})

const CHOICES = ["opus", "sonnet", "haiku"].map((value) => ({
  value,
  name: value,
  description: `the latest ${value}`,
  group: "Aliases",
}))

const drawn = (onChange: (value: string) => void) => {
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  roots.push(root)
  act(() => root.render(<Combobox label="Model" value="opus" choices={CHOICES} onChange={onChange} />))
  return host.querySelector<HTMLInputElement>("[role=combobox]") as HTMLInputElement
}

const typed = (field: HTMLInputElement, text: string) =>
  act(() => {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
    set?.call(field, text)
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })

const pressed = (field: HTMLInputElement, key: string) =>
  act(() => field.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true })))

const options = () => [...document.querySelectorAll<HTMLElement>("[role=option]")]

const names = () => options().map((option) => option.querySelector(".kit-menu-name")?.textContent)

describe("a combobox", () => {
  it("is a field named for its setting that opens a list of the choices, the saved one checked", () => {
    const field = drawn(() => undefined)
    expect(field.getAttribute("aria-label")).toBe("Model")
    expect(field.value).toBe("opus")
    expect(field.getAttribute("aria-expanded")).toBe("false")
    pressed(field, "ArrowDown")
    expect(field.getAttribute("aria-expanded")).toBe("true")
    const list = document.querySelector("[role=listbox]")
    expect(list?.getAttribute("aria-label")).toBe("Model")
    expect(field.getAttribute("aria-controls")).toBe(list?.id)
    expect(names()).toEqual(["opus", "sonnet", "haiku"])
    expect(document.querySelector("[role=listbox] fieldset legend")?.textContent).toBe("Aliases")
    expect(options()[0]?.querySelector(".kit-menu-icon")?.textContent).toBe("✓")
    expect(field.getAttribute("aria-activedescendant")).toBe(options()[0]?.id)
  })

  it("narrows the list as you type and offers what you typed as it is", () => {
    const saved: string[] = []
    const field = drawn((value) => saved.push(value))
    typed(field, "so")
    expect(names()).toEqual(["sonnet", "Use “so” as typed"])
    pressed(field, "ArrowDown")
    pressed(field, "Enter")
    expect(saved).toEqual(["sonnet"])
    expect(field.value).toBe("sonnet")
    expect(document.querySelector("[role=listbox]")).toBeNull()
  })

  it("keeps a value that isn't a choice on Return", () => {
    const saved: string[] = []
    const field = drawn((value) => saved.push(value))
    typed(field, "claude-opus-5-5")
    pressed(field, "Enter")
    expect(saved).toEqual(["claude-opus-5-5"])
  })

  it("picks a choice you press without saving the half you typed first", () => {
    const saved: string[] = []
    const field = drawn((value) => saved.push(value))
    typed(field, "hai")
    const haiku = options().find((option) => option.textContent?.includes("haiku"))
    act(() => haiku?.dispatchEvent(new MouseEvent("mousedown", { bubbles: true, cancelable: true })))
    expect(saved).toEqual(["haiku"])
  })
})

describe("a setting whose listed choices are open", () => {
  it("draws as a combobox of them and saves what you type past them", () => {
    Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
    const asked = Schema.decodeUnknownSync(SettingChoices)({
      setting: "model",
      open: true,
      choices: [{ value: "opus", detail: "the latest Opus", group: "Aliases" }],
    })
    const row: SettingRow = {
      pkg: "mozaic:tune",
      key: ["model"],
      section: "",
      label: "Model",
      doc: "",
      unit: null,
      shape: { kind: "text" },
      value: "opus",
      changed: false,
    }
    const saved: unknown[] = []
    const host = document.createElement("div")
    document.body.append(host)
    const root = createRoot(host)
    roots.push(root)
    act(() =>
      root.render(
        <RowControl
          row={row}
          said={{ choices: [asked], ranges: [] }}
          themes={[]}
          onSave={(_, value) => saved.push(value)}
        />,
      ),
    )
    const field = host.querySelector<HTMLInputElement>("[role=combobox]") as HTMLInputElement
    expect(field.value).toBe("opus")
    typed(field, "claude-opus-5-5")
    pressed(field, "Enter")
    expect(saved).toEqual(["claude-opus-5-5"])
  })
})
