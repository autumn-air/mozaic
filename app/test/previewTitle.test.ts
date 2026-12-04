// @vitest-environment jsdom
import { RegistryContext } from "@effect/atom-react"
import { AtomRegistry } from "effect/reactivity"
import { act, createElement } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it, vi } from "vitest"
import { aboutAtom, previewingAtom } from "../src/renderer/atoms.ts"
import { KeepPreview } from "../src/renderer/panel.ts"
import { panelType } from "../src/renderer/panelTypes.tsx"

const roots: Root[] = []

afterEach(() => {
  for (const root of roots.splice(0)) act(() => root.unmount())
})

const KIND = "mozaic:file"

const titled = (previewing: readonly string[]) => {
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
  const { Name } = panelType(KIND)
  act(() =>
    root.render(
      createElement(
        RegistryContext.Provider,
        { value: registry },
        createElement(KeepPreview.Provider, { value: kept }, createElement(Name, { panel: "file:1", kind: KIND })),
      ),
    ),
  )
  return { host, kept }
}

describe("a preview panel's name", () => {
  it("is in italics, and a double click keeps the panel", () => {
    const { host, kept } = titled(["file:1"])
    const name = host.querySelector("i.previewing")
    expect(name?.textContent).toBe("a.rs")
    act(() => name?.dispatchEvent(new MouseEvent("dblclick", { bubbles: true })))
    expect(kept).toHaveBeenCalledWith("file:1")
  })

  it("is plain on a panel that is its file's own", () => {
    const { host } = titled([])
    expect(host.querySelector("i")).toBeNull()
    expect(host.textContent).toBe("a.rs")
  })
})
