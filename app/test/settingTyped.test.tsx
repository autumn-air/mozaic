// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it } from "vitest"
import { Control } from "../src/renderer/SettingControls.tsx"
import type { SettingRow } from "../src/renderer/settingRows.ts"

const roots: Root[] = []

afterEach(() => {
  for (const root of roots.splice(0)) act(() => root.unmount())
  document.body.innerHTML = ""
})

const row = (value: string): SettingRow => ({
  pkg: "t:x",
  key: ["question"],
  section: "",
  label: "Quick question",
  doc: "",
  unit: null,
  shape: { kind: "text" },
  value,
  changed: false,
})

const typed = (field: HTMLInputElement, text: string) =>
  act(() => {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
    set?.call(field, text)
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })

describe("a typed setting", () => {
  it("keeps what you're typing when a save comes back, and takes the saved value once you're done", () => {
    Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
    const saved: unknown[] = []
    const onSave = (_: SettingRow, value: unknown) => saved.push(value)
    const host = document.createElement("div")
    document.body.append(host)
    const root = createRoot(host)
    roots.push(root)
    act(() => root.render(<Control row={row("What is this?")} onSave={onSave} />))
    const field = host.querySelector<HTMLInputElement>("input[aria-label='Quick question']") as HTMLInputElement
    typed(field, "Why")
    act(() => root.render(<Control row={row("Explain this")} onSave={onSave} />))
    expect(field.value).toBe("Why")
    act(() => field.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })))
    expect(saved).toEqual(["Why"])
    act(() => root.render(<Control row={row("Why")} onSave={onSave} />))
    expect(field.value).toBe("Why")
    act(() => root.render(<Control row={row("Later")} onSave={onSave} />))
    expect(field.value).toBe("Later")
  })
})
