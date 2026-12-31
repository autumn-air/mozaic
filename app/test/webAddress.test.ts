// @vitest-environment jsdom
import { act, createElement } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it } from "vitest"
import { WebAddress } from "../src/renderer/WebAddress.tsx"

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const roots: Root[] = []

afterEach(() => {
  for (const root of roots.splice(0)) act(() => root.unmount())
  document.body.innerHTML = ""
})

const shown = (go?: (typed: string) => Promise<string | null>) => {
  const typed: string[] = []
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  roots.push(root)
  const heard = go ?? (async () => null)
  const draw = (url: string) =>
    act(() =>
      root.render(
        createElement(WebAddress, {
          url,
          go: (text: string) => {
            typed.push(text)
            return heard(text)
          },
        }),
      ),
    )
  draw("http://a/cart")
  const button = () => host.querySelector("button")
  const field = () => host.querySelector("input")
  const edit = () => act(() => button()?.click())
  const type = (text: string) =>
    act(() => {
      const input = field() as HTMLInputElement
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(input, text)
      input.dispatchEvent(new Event("input", { bubbles: true }))
    })
  const press = (key: string) =>
    act(async () => {
      field()?.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true }))
    })
  return { host, typed, button, field, edit, type, press, draw }
}

describe("a web panel's address", () => {
  it("is a named button that turns into a field with the address selected", () => {
    const { button, field, edit } = shown()
    expect(button()?.textContent).toBe("http://a/cart")
    expect(button()?.getAttribute("aria-label")).toBe("Edit address http://a/cart")
    edit()
    expect(field()?.getAttribute("aria-label")).toBe("Address")
    expect(field()?.value).toBe("http://a/cart")
    expect(document.activeElement).toBe(field())
    expect(field()?.selectionEnd).toBe("http://a/cart".length)
  })

  it("goes to what you typed on Return", async () => {
    const { typed, field, button, edit, type, press } = shown()
    edit()
    type("localhost:4201")
    await press("Enter")
    expect(typed).toEqual(["localhost:4201"])
    expect(field()).toBeNull()
    expect(document.activeElement).toBe(button())
  })

  it("puts the address back on Escape, and goes nowhere", async () => {
    const { typed, field, button, edit, type, press } = shown()
    edit()
    type("example.com")
    await press("Escape")
    expect(typed).toEqual([])
    expect(field()).toBeNull()
    expect(button()?.textContent).toBe("http://a/cart")
    expect(document.activeElement).toBe(button())
  })

  it("says why an address was refused and stays open", async () => {
    const { host, field, edit, type, press } = shown(async () => "`file:/x` isn't an http or https address")
    edit()
    type("file:/x")
    await press("Enter")
    expect(host.querySelector("[role=alert]")?.textContent).toBe("`file:/x` isn't an http or https address")
    expect(field()?.value).toBe("file:/x")
  })

  it("keeps what you are typing while the page moves on", () => {
    const { field, edit, type, draw } = shown()
    edit()
    type("exa")
    draw("http://a/other")
    expect(field()?.value).toBe("exa")
  })

  it("is plain text where there is nothing to send it to", () => {
    const host = document.createElement("div")
    const root = createRoot(host)
    roots.push(root)
    act(() => root.render(createElement(WebAddress, { url: "http://a/", go: null })))
    expect(host.querySelector("button")).toBeNull()
    expect(host.textContent).toBe("http://a/")
  })
})
