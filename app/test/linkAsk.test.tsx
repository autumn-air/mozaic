// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest"
import { LinkAsk } from "../src/renderer/LinkHost.tsx"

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

const asked = () => {
  const calls = { mozaic: 0, browser: 0, closed: 0 }
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  roots.push(root)
  act(() =>
    root.render(
      <LinkAsk
        anchor={{ left: 10, top: 10, bottom: 24 }}
        onMozaic={() => calls.mozaic++}
        onBrowser={() => calls.browser++}
        onClose={() => calls.closed++}
      />,
    ),
  )
  return calls
}

const items = () => [...document.querySelectorAll<HTMLElement>("[role=menuitem]")]

describe("the popover that asks where a link opens", () => {
  it("is a labeled menu of Open in Mozaic then Open in browser, the first focused", () => {
    asked()
    expect(document.querySelector("[role=menu]")?.getAttribute("aria-label")).toBe("Open link")
    expect(items().map((each) => each.textContent)).toEqual(["Open in Mozaic", "Open in browser"])
    expect(document.activeElement).toBe(items()[0])
  })

  it("opens in Mozaic when the focused first button is activated, as Return does", () => {
    const calls = asked()
    act(() => (document.activeElement as HTMLElement).click())
    expect(calls).toEqual({ mozaic: 1, browser: 0, closed: 1 })
  })

  it("opens in the browser from the second button", () => {
    const calls = asked()
    act(() => items()[1]?.click())
    expect(calls).toEqual({ mozaic: 0, browser: 1, closed: 1 })
  })

  it("cancels on Escape without opening anything", () => {
    const calls = asked()
    act(() => {
      items()[0]?.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }))
    })
    expect(calls).toEqual({ mozaic: 0, browser: 0, closed: 1 })
  })
})
