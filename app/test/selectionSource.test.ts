// @vitest-environment jsdom
import { afterEach, describe, expect, it } from "vitest"
import { withPanelName } from "../src/renderer/selections.ts"
import { selectedInPanel } from "../src/renderer/textMenu.ts"

const page = (html: string) => {
  document.body.innerHTML = html
  return document.body
}

const select = (element: Element) => {
  const range = document.createRange()
  range.selectNodeContents(element)
  const selected = getSelection()
  selected?.removeAllRanges()
  selected?.addRange(range)
  return element
}

afterEach(() => {
  getSelection()?.removeAllRanges()
  document.body.innerHTML = ""
})

describe("where selected text came from", () => {
  it("names a terminal command's block by its entry and command", () => {
    const body = page(
      `<section data-panel="terminal:1"><article data-about="mozaic:terminal" data-entry="17" data-entry-title="npm test"><pre><span id="out">3 passed</span></pre></article></section>`,
    )
    const selection = selectedInPanel(select(body.querySelector("#out") as Element))
    expect(selection).toMatchObject({ about: "mozaic:terminal", entry: "17", title: "npm test", text: "3 passed" })
  })

  it("names one of Claude's answers by its entry and prompt", () => {
    const body = page(
      `<section data-panel="agent:1"><article data-about="mozaic:agent" data-entry="4" data-entry-title="why did it say this?"><p id="said">Tune-ups restarts alone.</p></article></section>`,
    )
    const selection = selectedInPanel(select(body.querySelector("#said") as Element))
    expect(selection).toMatchObject({ entry: "4", title: "why did it say this?" })
  })

  it("names a sketch's text by the heading or question above it", () => {
    const body = page(
      `<section data-panel="sketch:1"><h3>1. Tune-ups Ideas</h3><p>one</p><h3>2. What's new</h3><p id="text">may it reach the web</p></section>`,
    )
    const selection = selectedInPanel(select(body.querySelector("#text") as Element))
    expect(selection).toMatchObject({ entry: null, title: "2. What's new" })
  })

  it("names an options block's question for text inside its cards", () => {
    const body = page(
      `<section data-panel="sketch:1"><h3>Intro</h3><fieldset><legend class="kit-options-label">Source</legend><label><span id="card">A line above the quote</span></label></fieldset></section>`,
    )
    expect(selectedInPanel(select(body.querySelector("#card") as Element))).toMatchObject({ title: "Source" })
  })

  it("leaves the title empty where nothing says where it is from", () => {
    const body = page(`<section data-panel="x:1"><p id="text">plain</p></section>`)
    expect(selectedInPanel(select(body.querySelector("#text") as Element))).toMatchObject({ title: null, entry: null })
  })

  it("puts the panel's name before the heading, and keeps an entry's own title", () => {
    const base = {
      panel: "sketch:1",
      path: null,
      firstLine: null,
      lastLine: null,
      text: "x",
      url: null,
      title: "2. What's new",
      entry: null,
      about: null,
      key: null,
      picture: null,
    }
    expect(withPanelName(base, "Open picks").title).toBe("Open picks · 2. What's new")
    expect(withPanelName({ ...base, title: null }, "Open picks").title).toBe("Open picks")
    expect(withPanelName({ ...base, title: null }, null).title).toBeNull()
    const command = { ...base, entry: "17", title: "npm test" }
    expect(withPanelName(command, "Terminal")).toEqual(command)
    const file = { ...base, path: "/a.rs", title: null }
    expect(withPanelName(file, "a.rs")).toEqual(file)
  })
})
