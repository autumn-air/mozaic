// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest"
import { NameValueTable } from "../src/renderer/NameValueTable.tsx"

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

const LINES = ["rust = rust-analyzer", "typescript = typescript-language-server --stdio"]

const drawn = (onSave: (lines: readonly string[]) => void) => {
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  roots.push(root)
  act(() => root.render(<NameValueTable label="Servers" lines={LINES} choices={[]} onSave={onSave} />))
  return host
}

const field = (host: HTMLElement, name: string) =>
  host.querySelector<HTMLInputElement>(`input[aria-label='${name}']`) as HTMLInputElement

const typed = (input: HTMLInputElement, text: string) =>
  act(() => {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
    set?.call(input, text)
    input.dispatchEvent(new Event("input", { bubbles: true }))
  })

const enter = (input: HTMLInputElement) =>
  act(() => input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })))

describe("a name = value setting", () => {
  it("is a row for each line, its name a combobox and its value a field", () => {
    const host = drawn(() => undefined)
    expect(field(host, "Name, row 1 of Servers").value).toBe("rust")
    expect(field(host, "Name, row 1 of Servers").getAttribute("role")).toBe("combobox")
    expect(field(host, "Value, row 2 of Servers").value).toBe("typescript-language-server --stdio")
  })

  it("saves a changed value in its line, and drops a removed row", () => {
    const saved: (readonly string[])[] = []
    const host = drawn((lines) => saved.push(lines))
    typed(field(host, "Value, row 1 of Servers"), "rust-analyzer --log")
    enter(field(host, "Value, row 1 of Servers"))
    act(() => host.querySelector<HTMLButtonElement>("[aria-label='Remove row 2 of Servers']")?.click())
    expect(saved).toEqual([["rust = rust-analyzer --log", LINES[1]], [LINES[0]]])
  })

  it("adds a row once it has a name and a value", () => {
    const saved: (readonly string[])[] = []
    const host = drawn((lines) => saved.push(lines))
    act(() => host.querySelector<HTMLButtonElement>("[aria-label='Add a row to Servers']")?.click())
    typed(field(host, "Name, the new row of Servers"), "csharp")
    enter(field(host, "Name, the new row of Servers"))
    expect(saved).toEqual([])
    typed(field(host, "Value, the new row of Servers"), "csharp-ls")
    enter(field(host, "Value, the new row of Servers"))
    expect(saved).toEqual([[...LINES, "csharp = csharp-ls"]])
  })
})
