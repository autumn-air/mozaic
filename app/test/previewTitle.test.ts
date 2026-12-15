// @vitest-environment jsdom
import { RegistryContext } from "@effect/atom-react"
import { AtomRegistry } from "effect/reactivity"
import { act, createElement } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it, vi } from "vitest"
import { aboutAtom, previewingAtom } from "../src/renderer/atoms.ts"
import { KeepPreview } from "../src/renderer/panel.ts"
import { KeepButton, KeepMenuItem, panelType } from "../src/renderer/panelTypes.tsx"

const roots: Root[] = []

afterEach(() => {
  for (const root of roots.splice(0)) act(() => root.unmount())
})

const KIND = "mozaic:file"

const titled = (previewing: readonly string[], part: "Name" | "Keep" | "Menu" = "Name") => {
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
  const kept = vi.fn()
  const registry = AtomRegistry.make({
    initialValues: [
      [aboutAtom, new Map([["file:1", { cwd: null, key: "/repo/a.rs", name: "a.rs" }]])],
      [previewingAtom, new Set(previewing)],
    ],
  })
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  roots.push(root)
  const closed = vi.fn()
  const Part =
    part === "Name"
      ? panelType(KIND).Name
      : part === "Keep"
        ? KeepButton
        : (props: { panel: string }) => createElement(KeepMenuItem, { ...props, onChosen: closed })
  act(() =>
    root.render(
      createElement(
        RegistryContext.Provider,
        { value: registry },
        createElement(KeepPreview.Provider, { value: kept }, createElement(Part, { panel: "file:1", kind: KIND })),
      ),
    ),
  )
  return { host, kept, closed }
}

describe("a preview panel's name", () => {
  it("has a Preview label, and a double click on its title keeps the panel", () => {
    const { host, kept } = titled(["file:1"])
    const name = host.querySelector("span:not(.ft)")
    expect(name?.textContent).toBe("a.rs")
    expect(host.querySelector(".preview-badge")?.textContent).toBe("Preview")
    act(() => name?.dispatchEvent(new MouseEvent("dblclick", { bubbles: true })))
    expect(kept).toHaveBeenCalledWith("file:1")
  })

  it("is plain on a panel that is its file's own", () => {
    const { host } = titled([])
    expect(host.textContent).toBe("RSa.rs")
    expect(host.querySelector("span:not(.ft)")?.textContent ?? host.textContent?.replace("RS", "")).toBe("a.rs")
  })
})

describe("a preview panel's Keep button", () => {
  it("keeps the panel when pressed", () => {
    const { host, kept } = titled(["file:1"], "Keep")
    const button = host.querySelector("button")
    expect(button?.textContent).toBe("Keep")
    act(() => button?.dispatchEvent(new MouseEvent("click", { bubbles: true })))
    expect(kept).toHaveBeenCalledWith("file:1")
  })

  it("is not there on a panel that is its file's own", () => {
    expect(titled([], "Keep").host.querySelector("button")).toBeNull()
  })
})

describe("a preview panel's Keep menu item", () => {
  it("keeps the panel and closes the menu when chosen", () => {
    const { host, kept, closed } = titled(["file:1"], "Menu")
    const item = host.querySelector("[role=menuitem]")
    expect(item?.textContent).toContain("Keep")
    act(() => item?.dispatchEvent(new MouseEvent("click", { bubbles: true })))
    expect(kept).toHaveBeenCalledWith("file:1")
    expect(closed).toHaveBeenCalled()
  })

  it("is not in the menu of a panel that is its file's own", () => {
    expect(titled([], "Menu").host.querySelector("[role=menuitem]")).toBeNull()
  })
})
