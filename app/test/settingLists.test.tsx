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

const chips = (host: HTMLElement) => [...host.querySelectorAll(".kit-chip-label")].map((each) => each.textContent)

describe("a list setting", () => {
  it("draws each item as a chip whose × saves the list without it, then a field to add one", () => {
    const saved: unknown[] = []
    const host = drawn(row("Quiet commands", ["vim", "ssh"], null), (_, value) => saved.push(value))
    expect(chips(host)).toEqual(["vim", "ssh"])
    act(() => host.querySelector<HTMLButtonElement>("[aria-label='Remove vim from Quiet commands']")?.click())
    expect(saved).toEqual([["ssh"]])
    expect(host.querySelector("input[aria-label='Add to Quiet commands']")).not.toBeNull()
  })

  it("of folders adds one with the folder picker in place of a field", async () => {
    const saved: unknown[] = []
    const chooseFile = vi.fn(async () => "/work/web")
    vi.stubGlobal("mozaic", { chooseFile })
    const host = drawn(row("Folders", ["/work/api"], "folder-path"), (_, value) => saved.push(value))
    expect(chips(host)).toEqual(["/work/api"])
    expect(host.querySelector("input")).toBeNull()
    const add = [...host.querySelectorAll("button")].find((button) => button.textContent === "Add a folder…")
    await act(async () => add?.click())
    expect(chooseFile).toHaveBeenCalledWith("folder")
    expect(saved).toEqual([["/work/api", "/work/web"]])
  })
})
