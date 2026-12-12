// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest"
import type { Action } from "../src/generated/mozaic_ui.ts"
import { foldedChoices } from "../src/renderer/KitPage.tsx"
import { Segment } from "../src/renderer/Segment.tsx"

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

const action = (label: string, icon: string | null): Action => ({
  label,
  request: "x/y",
  payload: "{}",
  strm: null,
  confirm: null,
  emphasis: null,
  icon,
  hint: null,
})

const opened = (actions: readonly Action[]) => {
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  roots.push(root)
  act(() => root.render(<Segment text="⋯" choices={foldedChoices(actions, () => undefined)} />))
  act(() => host.querySelector<HTMLButtonElement>("[aria-haspopup=menu]")?.click())
  return [...document.querySelectorAll("[role=menuitem]")].map((each) => ({
    label: each.querySelector(".kit-menu-name")?.textContent,
    icon: each.querySelector(".kit-menu-icon svg")?.getAttribute("data-icon") ?? null,
  }))
}

describe("an action folded into a header's ⋯ menu", () => {
  it("keeps its icon, and shows none for an icon Mozaic doesn't have", () => {
    expect(opened([action("Copy link", "copy"), action("Plain", null), action("Odd", "no-such-icon")])).toEqual([
      { label: "Copy link", icon: "copy" },
      { label: "Plain", icon: null },
      { label: "Odd", icon: null },
    ])
  })
})
