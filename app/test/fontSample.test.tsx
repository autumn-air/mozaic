// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest"
import { Dropdown } from "../src/renderer/Dropdown.tsx"
import { FONT_SAMPLE } from "../src/renderer/fonts.ts"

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

describe("a dropdown choice with a face", () => {
  it("names itself in the interface font, after a sample drawn in its face", () => {
    Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
    const host = document.createElement("div")
    document.body.append(host)
    const root = createRoot(host)
    roots.push(root)
    const choice = { value: "Webdings", name: "Webdings", description: null, group: null, face: '"Webdings"' }
    act(() =>
      root.render(
        <Dropdown label="Font" current="" choices={[choice]} onChoose={() => undefined}>
          Default
        </Dropdown>,
      ),
    )
    act(() => host.querySelector<HTMLButtonElement>("[aria-haspopup=menu]")?.click())
    const item = document.querySelector<HTMLElement>("[role=menuitem]")
    expect(item?.style.fontFamily).toBe("")
    const sample = item?.querySelector<HTMLElement>(".font-sample")
    expect(sample?.textContent).toBe(FONT_SAMPLE)
    expect(sample?.style.fontFamily).toContain("Webdings")
    expect(sample?.getAttribute("aria-hidden")).toBe("true")
    expect(item?.textContent).toBe(`${FONT_SAMPLE}Webdings`)
  })
})
