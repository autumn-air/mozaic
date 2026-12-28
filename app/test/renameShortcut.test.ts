// @vitest-environment jsdom
import { act } from "react"
import { afterEach, beforeAll, describe, expect, it } from "vitest"
import type { Block } from "../src/generated/mozaic_ui.ts"
import { keycaps, spokenKeys } from "../src/renderer/shortcutKeys.ts"
import { click, closeKits, drawnKit, press, settled, stubBrowser } from "./kitHarness.ts"

beforeAll(stubBrowser)
afterEach(closeKits)

describe("a shortcut chip", () => {
  it("writes each key of an Electron or lowercase shortcut in its own cap, modifiers in the Mac's order", () => {
    expect(keycaps("CmdOrCtrl+Shift+K")).toEqual(["⇧", "⌘", "K"])
    expect(keycaps("shift+cmd+p")).toEqual(["⇧", "⌘", "P"])
    expect(keycaps("Ctrl+Alt+Return")).toEqual(["⌃", "⌥", "↩"])
    expect(keycaps("CmdOrCtrl+Plus")).toEqual(["⌘", "+"])
    expect(keycaps("")).toEqual([])
  })

  it("is read as words", () => {
    expect(spokenKeys(keycaps("Cmd+Shift+Up"))).toBe("Shift Command Up arrow")
    const { host } = drawnKit([{ _tag: "shortcut", value: "Cmd+P" }])
    expect(host.querySelector(".kit-shortcut")?.getAttribute("aria-label")).toBe("Command P")
    expect([...host.querySelectorAll("kbd")].map((each) => each.textContent)).toEqual(["⌘", "P"])
  })
})

const header = (title: string): Block => ({
  _tag: "header",
  title,
  subtitle: null,
  description: null,
  glyph: null,
  color: null,
  icon: null,
  badges: [],
  primary: null,
  actions: [],
  menu: [],
  rename: { request: "x/rename", payload: '{"id":"n"}', field: "title", placeholder: "Title" },
})

const pencil = (host: Element) => host.querySelector<HTMLButtonElement>(".kit-rename")
const field = (host: Element) => host.querySelector<HTMLInputElement>(".kit-rename-field")

const typed = (input: HTMLInputElement, text: string) =>
  act(() => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(input, text)
    input.dispatchEvent(new Event("input", { bubbles: true }))
  })

describe("renaming in place", () => {
  it("opens the title in a box on the pencil and sends it on Enter, focus back on the pencil", async () => {
    const { host, sent } = drawnKit([header("Build notes")])
    expect(pencil(host)?.getAttribute("aria-label")).toBe("Rename Build notes")
    click(pencil(host))
    const input = field(host) as HTMLInputElement
    expect(input.value).toBe("Build notes")
    expect(document.activeElement).toBe(input)
    typed(input, "Deploy notes")
    press(input, "Enter")
    await settled()
    expect(sent).toEqual([{ strm: "app:x", typ: "x/rename", payload: { id: "n", title: "Deploy notes" } }])
    expect(document.activeElement).toBe(pencil(host))
  })

  it("puts the title back on Esc and sends nothing", async () => {
    const { host, sent } = drawnKit([header("Build notes")])
    click(pencil(host))
    typed(field(host) as HTMLInputElement, "Other")
    press(field(host), "Escape")
    await settled()
    expect(sent).toEqual([])
    expect(host.querySelector("h2")?.textContent).toBe("Build notes")
  })

  it("saves when the box loses focus", async () => {
    const { host, sent } = drawnKit([header("Build notes")])
    click(pencil(host))
    typed(field(host) as HTMLInputElement, "Left")
    act(() => field(host)?.blur())
    await settled()
    expect(sent.map(({ payload }) => payload)).toEqual([{ id: "n", title: "Left" }])
  })

  it("edits a section heading too, and draws no pencil without rename", () => {
    const section: Block = {
      _tag: "section",
      title: "Today",
      count: null,
      folds: null,
      closed: null,
      sort: null,
      actions: [],
      priority: null,
      remember: null,
      check: null,
      rename: { request: "x/rename", payload: "{}", field: "title", placeholder: "Title" },
    }
    const { host, draw } = drawnKit([section])
    click(pencil(host))
    expect(field(host)?.value).toBe("Today")
    draw([{ ...section, rename: null }])
    expect(pencil(host)).toBeNull()
  })
})
