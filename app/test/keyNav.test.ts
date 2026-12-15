// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it } from "vitest"
import { installKeyNav } from "../src/renderer/keyNav.ts"

const key = (target: Element, key: string, init: KeyboardEventInit = {}) =>
  target.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, ...init }))

const navigating = () => document.documentElement.getAttribute("data-nav") === "keys"

describe("keyboard navigation state", () => {
  let remove: () => void
  beforeEach(() => {
    document.body.innerHTML = `<button id="b">Go</button><textarea id="t"></textarea>`
    remove = installKeyNav()
  })
  afterEach(() => remove())

  it("is off at the start, after a pointer down, and after code moves focus", () => {
    expect(navigating()).toBe(false)
    document.getElementById("b")?.dispatchEvent(new Event("pointerdown", { bubbles: true }))
    expect(navigating()).toBe(false)
    document.getElementById("t")?.focus()
    expect(navigating()).toBe(false)
  })

  it("turns on with Tab or Shift+Tab", () => {
    key(document.body, "Tab")
    expect(navigating()).toBe(true)
    remove()
    remove = installKeyNav()
    key(document.body, "Tab", { shiftKey: true })
    expect(navigating()).toBe(true)
  })

  it("turns off on a pointer down", () => {
    key(document.body, "Tab")
    document.getElementById("b")?.dispatchEvent(new Event("pointerdown", { bubbles: true }))
    expect(navigating()).toBe(false)
  })

  it("turns off when a character is typed in a field, but not on other keys or outside a field", () => {
    const field = document.getElementById("t") as HTMLElement
    key(document.body, "Tab")
    key(document.getElementById("b") as HTMLElement, "a")
    expect(navigating()).toBe(true)
    key(field, "Shift", { shiftKey: true })
    key(field, "c", { metaKey: true })
    expect(navigating()).toBe(true)
    key(field, "a")
    expect(navigating()).toBe(false)
  })
})
