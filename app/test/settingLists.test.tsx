// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it, vi } from "vitest"
import { Control } from "../src/renderer/SettingControls.tsx"
import type { SettingRow } from "../src/renderer/settingRows.ts"

const roots: Root[] = []

afterEach(() => {
  for (const root of roots.splice(0)) act(() => root.unmount())
  document.body.innerHTML = ""
  vi.unstubAllGlobals()
})

const row = (label: string, value: readonly string[], unit: string | null): SettingRow => ({
  pkg: "t:x",
  key: [label.toLowerCase()],
  section: "",
  label,
  doc: "",
  unit,
  shape: { kind: "list", of: { kind: "text" } },
  value,
  changed: false,
})

const drawn = (setting: SettingRow, onSave: (row: SettingRow, value: unknown) => void) => {
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  roots.push(root)
  act(() => root.render(<Control row={setting} onSave={onSave} />))
  return host
}

const typed = (field: HTMLInputElement, text: string) =>
  act(() => {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
    set?.call(field, text)
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })

const chips = (host: HTMLElement) => [...host.querySelectorAll(".kit-chip-label")].map((each) => each.textContent)

describe("a list setting", () => {
  it("draws each item as a chip whose × saves the list without it", () => {
    const saved: unknown[] = []
    const host = drawn(row("Quiet commands", ["vim", "ssh"], null), (_, value) => saved.push(value))
    expect(chips(host)).toEqual(["vim", "ssh", "+ Add"])
    act(() => host.querySelector<HTMLButtonElement>("[aria-label='Remove vim from Quiet commands']")?.click())
    expect(saved).toEqual([["ssh"]])
  })

  it("ends with + Add, which becomes a field that adds each item on Return and goes back when you leave it", () => {
    const saved: unknown[] = []
    const host = drawn(row("Quiet commands", ["vim"], null), (_, value) => saved.push(value))
    expect(host.querySelector("input")).toBeNull()
    act(() => host.querySelector<HTMLButtonElement>("[aria-label='Add to Quiet commands']")?.click())
    const field = host.querySelector<HTMLInputElement>("input[aria-label='Add to Quiet commands']")
    expect(document.activeElement).toBe(field)
    if (!field) return
    typed(field, " htop ")
    act(() => field.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })))
    expect(saved).toEqual([["vim", "htop"]])
    expect(field.value).toBe("")
    typed(field, "vim")
    act(() => field.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })))
    expect(saved).toEqual([["vim", "htop"]])
    act(() => field.dispatchEvent(new FocusEvent("focusout", { bubbles: true })))
    expect(host.querySelector("input")).toBeNull()
    expect(chips(host).at(-1)).toBe("+ Add")
  })

  it("of folders adds one with the folder picker in place of a field", async () => {
    const saved: unknown[] = []
    const chooseFile = vi.fn(async () => "/work/web")
    vi.stubGlobal("mozaic", { chooseFile })
    const host = drawn(row("Folders", ["/work/api"], "folder-path"), (_, value) => saved.push(value))
    expect(chips(host).slice(0, -1)).toEqual(["/work/api"])
    expect(host.querySelector("input")).toBeNull()
    expect(chips(host).at(-1)).toBe("+ Add a folder…")
    const add = host.querySelector<HTMLButtonElement>("[aria-label='Add a folder to Folders']")
    await act(async () => add?.click())
    expect(chooseFile).toHaveBeenCalledWith("folder")
    expect(saved).toEqual([["/work/api", "/work/web"]])
  })
})
