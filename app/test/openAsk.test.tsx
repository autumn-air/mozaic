// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, describe, expect, it, vi } from "vitest"
import { OpenAsk } from "../src/renderer/OpenAsk.tsx"

afterEach(() => {
  document.body.innerHTML = ""
})

const DRAFT = "Should this ask the server whether the file arrived?"

function draw(draft: boolean, onKeep = vi.fn(async () => true)) {
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
  const host = document.createElement("div")
  document.body.append(host)
  act(() =>
    createRoot(host).render(
      <OpenAsk label="Comment" placeholder="" lines={3} initial={DRAFT} draft={draft} onKeep={onKeep} />,
    ),
  )
  return { host, onKeep }
}

function type(field: HTMLTextAreaElement, text: string) {
  const set = Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value")?.set
  act(() => {
    set?.call(field, text)
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })
}

describe("an open field that is a draft", () => {
  it("shows its text as text until you click it", () => {
    const { host } = draw(true)
    expect(host.querySelector("textarea")).toBeNull()
    expect(host.textContent).toContain(DRAFT)
  })

  it("becomes the editable box with the text in it when clicked", () => {
    const { host } = draw(true)
    act(() => host.querySelector<HTMLElement>("[data-draft]")?.click())
    expect(host.querySelector("textarea")?.value).toBe(DRAFT)
  })

  it("sends what you typed when the box loses focus, and goes back to text", () => {
    const { host, onKeep } = draw(true)
    act(() => host.querySelector<HTMLElement>("[data-draft]")?.click())
    const field = host.querySelector("textarea") as HTMLTextAreaElement
    type(field, "Ask the server first.")
    act(() => field.dispatchEvent(new FocusEvent("focusout", { bubbles: true })))
    expect(onKeep).toHaveBeenCalledWith("Ask the server first.")
    expect(host.querySelector("textarea")).toBeNull()
    expect(host.textContent).toContain("Ask the server first.")
  })

  it("puts back the words from before the edit on Escape, ends editing and sends nothing", () => {
    const { host, onKeep } = draw(true)
    act(() => host.querySelector<HTMLElement>("[data-draft]")?.click())
    const field = host.querySelector("textarea") as HTMLTextAreaElement
    type(field, "Something else.")
    act(() => field.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true })))
    expect(host.querySelector("textarea")).toBeNull()
    expect(host.textContent).toContain(DRAFT)
    expect(host.textContent).not.toContain("Something else.")
    expect(onKeep).not.toHaveBeenCalled()
  })

  it("on Escape sends the old words back when the edit had already been sent", async () => {
    vi.useFakeTimers()
    try {
      const { host, onKeep } = draw(true)
      act(() => host.querySelector<HTMLElement>("[data-draft]")?.click())
      const field = host.querySelector("textarea") as HTMLTextAreaElement
      type(field, "Sent already.")
      await act(async () => {
        await vi.advanceTimersByTimeAsync(1000)
      })
      expect(onKeep).toHaveBeenLastCalledWith("Sent already.")
      act(() => field.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true })))
      expect(onKeep).toHaveBeenLastCalledWith(DRAFT)
    } finally {
      vi.useRealTimers()
    }
  })

  it("is the plain box when it isn't a draft", () => {
    const { host } = draw(false)
    expect(host.querySelector("textarea")?.value).toBe(DRAFT)
  })
})

describe("an open field of one line", () => {
  const drawLine = () => {
    Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
    const host = document.createElement("div")
    document.body.append(host)
    const onKeep = vi.fn(async () => true)
    act(() => createRoot(host).render(<OpenAsk label="Search" placeholder="" lines={1} initial="" onKeep={onKeep} />))
    const field = host.querySelector("input") as HTMLInputElement
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
    const put = (text: string) =>
      act(() => {
        set?.call(field, text)
        field.dispatchEvent(new Event("input", { bubbles: true }))
      })
    const enter = () => act(() => field.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })))
    return { host, field, onKeep, put, enter }
  }

  it("is a focused line, not a box", () => {
    const { host, field } = drawLine()
    expect(host.querySelector("textarea")).toBeNull()
    expect(document.activeElement).toBe(field)
  })

  it("sends at once on Enter, and again on the next Enter", () => {
    const { onKeep, put, enter } = drawLine()
    put("applyDiscount")
    enter()
    expect(onKeep).toHaveBeenCalledTimes(1)
    enter()
    expect(onKeep).toHaveBeenCalledTimes(2)
    expect(onKeep).toHaveBeenLastCalledWith("applyDiscount")
  })
})
