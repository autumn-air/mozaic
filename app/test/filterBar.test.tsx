// @vitest-environment jsdom
import { RegistryContext } from "@effect/atom-react"
import { AtomRegistry } from "effect/reactivity"
import { act, createElement } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it } from "vitest"
import { FilterBar } from "../src/renderer/FilterBar.tsx"
import { counted, EVERYTHING, ofEntry } from "../src/renderer/filtering.ts"

const roots: Root[] = []

afterEach(() => {
  for (const root of roots.splice(0)) act(() => root.unmount())
  document.body.innerHTML = ""
})

const filter = (chips: { label: string; tag: string }[]) => ({
  placeholder: "Search",
  current: null,
  chips: chips.map(({ label, tag }) => ({ label, tag, tone: null, sends: null })),
})

const drawn = (chips: { label: string; tag: string }[]) => {
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  roots.push(root)
  const block = filter(chips)
  act(() =>
    root.render(
      createElement(
        RegistryContext.Provider,
        { value: AtomRegistry.make() },
        createElement(FilterBar, {
          filter: block,
          chips: counted(block, [].map(ofEntry), ""),
          narrowing: EVERYTHING,
          onNarrow: () => {},
          onSend: () => {},
        }),
      ),
    ),
  )
  return host
}

describe("the filter bar", () => {
  it("keeps the Show menu one line, with its own choices only", () => {
    const host = drawn([{ label: "Yours", tag: "yours" }])
    const menu = host.querySelector<HTMLElement>(".kit-filter-pick")
    expect(menu?.textContent).toBe("Show: All 0▾")
    expect(host.querySelector("input[type=search]")).not.toBeNull()
  })

  it("has no Show menu when there is nothing to choose, as in the Store", () => {
    const host = drawn([])
    expect(host.querySelector(".kit-filter-pick")).toBeNull()
    expect(host.querySelector(".filter-chips")).toBeNull()
    expect(host.querySelector("input[type=search]")).not.toBeNull()
  })
})
