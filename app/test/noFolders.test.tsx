// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest"
import { NoFolders } from "../src/renderer/NoFolders.tsx"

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

const drawn = (onAdd: (folder: string) => void) => {
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  roots.push(root)
  act(() => root.render(<NoFolders onAdd={onAdd} />))
  return host
}

const typed = (field: HTMLInputElement, text: string) =>
  act(() => {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
    set?.call(field, text)
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })

const button = (host: HTMLElement, name: string) =>
  [...host.querySelectorAll("button")].find((each) => each.textContent?.includes(name)) as HTMLButtonElement

describe("Files with no folders", () => {
  it("offers a folder field with Choose… and an Add folder button that waits for a folder", () => {
    const host = drawn(() => {})
    expect(host.querySelector("[role=combobox][aria-label=Folder]")).not.toBeNull()
    expect(host.querySelector("[aria-label='Choose Folder']")?.textContent).toBe("Choose…")
    expect(button(host, "Add folder").disabled).toBe(true)
  })

  it("adds the folder you typed, then empties the field", () => {
    const added: string[] = []
    const host = drawn((folder) => added.push(folder))
    const field = host.querySelector<HTMLInputElement>("[role=combobox]") as HTMLInputElement
    typed(field, "/Users/me/repo")
    act(() => field.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })))
    expect(button(host, "Add folder").disabled).toBe(false)
    act(() => button(host, "Add folder").click())
    expect(added).toEqual(["/Users/me/repo"])
    expect(field.value).toBe("")
  })
})
