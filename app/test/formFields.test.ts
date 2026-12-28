// @vitest-environment jsdom
import { act } from "react"
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest"
import type { Block, FormField, FormInput } from "../src/generated/mozaic_ui.ts"
import { envLines, repeatedName } from "../src/renderer/pairsField.ts"
import { buttonNamed, click, closeKits, drawnKit, press, settled, stubBrowser } from "./kitHarness.ts"

beforeAll(stubBrowser)
afterEach(() => {
  vi.useRealTimers()
  closeKits()
})

const field = (name: string, input: FormInput, value = ""): FormField => ({
  name,
  label: name,
  input,
  value,
  segmented: null,
})

let drawnForms = 0

const form = (fields: readonly FormField[]): Block => ({
  _tag: "form",
  fields,
  buttons: [
    {
      label: "Save",
      request: `x/save${drawnForms++}`,
      payload: "{}",
      strm: null,
      confirm: null,
      emphasis: null,
      icon: null,
      hint: null,
    },
  ],
  off: null,
  preview: null,
  anchor: null,
})

const typed = (input: Element | null, text: string) =>
  act(() => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(input, text)
    input?.dispatchEvent(new Event("input", { bubbles: true }))
  })

const paste = (input: Element | null, text: string) =>
  act(() => {
    const event = new Event("paste", { bubbles: true, cancelable: true })
    Object.defineProperty(event, "clipboardData", { value: { getData: () => text } })
    input?.dispatchEvent(event)
  })

const listed: FormInput = { _tag: "list", placeholder: "Add another…" }
const paired: FormInput = { _tag: "pairs", namePlaceholder: "NAME", valuePlaceholder: null }
const timed: FormInput = { _tag: "moment", quick: ["In 1 hour", "gibberish"], min: null, max: null }
const slid: FormInput = { _tag: "slider", min: 1, max: 9, step: null, suffix: "px" }
const colored: FormInput = { _tag: "color", palette: ["red", "blue"] }

const chips = (host: Element) => [...host.querySelectorAll(".kit-list-field .kit-chip-label")].map((c) => c.textContent)

describe("a list field", () => {
  it("adds on Enter and comma, adds each pasted line, and removes with × or Backspace", () => {
    const { host } = drawnKit([form([field("folders", listed, '["dist"]')])])
    const box = host.querySelector(".kit-list-input")
    typed(box, "target")
    press(box, "Enter")
    typed(box, "out,")
    paste(box, "a\n\nb\n")
    expect(chips(host)).toEqual(["dist", "target", "out", "a", "b"])
    click(host.querySelector('[aria-label="Remove target"]'))
    press(box, "Backspace")
    expect(chips(host)).toEqual(["dist", "out", "a"])
    press(box, "Enter")
    expect(chips(host)).toEqual(["dist", "out", "a"])
  })
})

describe("a pairs field", () => {
  it("reads a .env paste", () => {
    expect(envLines('# comment\nexport A=1\nB="two words"\n\nnot a line\nC=')).toEqual([
      { name: "A", value: "1" },
      { name: "B", value: "two words" },
      { name: "C", value: "" },
    ])
    expect(repeatedName('[{"name":"A","value":"1"},{"name":"A","value":"2"}]')).toBe("A")
  })

  it("fills rows from a paste, and a name used twice says so and stops the button", () => {
    const { host } = drawnKit([form([field("env", paired)])])
    paste(host.querySelector('[aria-label="Name in env, row 1"]'), "A=1\nB=2")
    const names = () =>
      [...host.querySelectorAll<HTMLInputElement>('[aria-label^="Name in"]')].map((each) => each.value)
    expect(names()).toEqual(["A", "B"])
    click(buttonNamed(host, "+ Add a row"))
    typed(host.querySelector('[aria-label="Name in env, row 3"]'), "A")
    expect(host.textContent).toContain("A is used twice")
    expect(buttonNamed(host, "Save")?.disabled).toBe(true)
    click(host.querySelector('[aria-label="Remove row 3 of env"]'))
    expect(buttonNamed(host, "Save")?.disabled).toBe(false)
  })
})

describe("a moment field", () => {
  it("offers only the chips it can read and says the date picked or typed", () => {
    vi.useFakeTimers({ toFake: ["Date"] })
    vi.setSystemTime(new Date(2026, 11, 18, 18, 0))
    const { host } = drawnKit([form([field("remind", timed)])])
    expect([...host.querySelectorAll(".kit-moment-chips button")].map((each) => each.textContent)).toEqual([
      "In 1 hour",
      "Pick…",
    ])
    click(buttonNamed(host, "In 1 hour"))
    expect(host.querySelector(".kit-moment-said")?.textContent).toBe("✓ Fri 18 Dec, 19:00 · in 1 hour")
    click(buttonNamed(host, "Pick…"))
    typed(host.querySelector('[aria-label="remind, date and time"]'), "whenever")
    expect(host.querySelector(".kit-moment-said")?.textContent).toBe("Not a date I understand")
    expect(host.querySelector<HTMLInputElement>('[aria-label="remind, date and time"]')?.value).toBe("whenever")
  })
})

describe("a form with one of each", () => {
  it("sends each field's shape", async () => {
    vi.useFakeTimers({ toFake: ["Date"] })
    vi.setSystemTime(new Date(2026, 11, 18, 18, 0))
    const { host, sent } = drawnKit([
      form([
        field("folders", listed, '["a"]'),
        field("env", paired, '[{"name":"A","value":"1"},{"name":"","value":""}]'),
        field("remind", timed),
        field("size", slid, "40"),
        field("color", colored, "blue"),
        field("empty", timed),
        field("bad", colored, "mauve"),
      ]),
    ])
    click(host.querySelectorAll(".kit-moment-chips button")[0])
    typed(host.querySelector('input[type="range"]'), "4")
    click(host.querySelector('[aria-label="red"]'))
    click(buttonNamed(host, "Save"))
    await settled()
    expect(sent[0]?.payload).toEqual({
      folders: ["a"],
      env: [{ name: "A", value: "1" }],
      remind: new Date(2026, 11, 18, 19, 0).getTime(),
      size: 4,
      color: "red",
    })
  })

  it("keeps a slider within its bounds and names its value", () => {
    const { host } = drawnKit([form([field("size", slid, "40")])])
    const slider = host.querySelector('input[type="range"]')
    expect(slider?.getAttribute("aria-valuetext")).toBe("9 px")
    expect(slider?.getAttribute("step")).toBe("1")
  })
})
