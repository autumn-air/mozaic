// @vitest-environment jsdom
import { AtomRegistry } from "effect/reactivity"
import { afterEach, beforeEach, describe, expect, it } from "vitest"
import {
  draftAtom,
  draftBaseAtom,
  editorTextAtom,
  keepComposersOfAtom,
  noteDraftAtom,
  scratchAtom,
} from "../src/renderer/atoms.ts"
import { rememberFocus, restoreFocus } from "../src/renderer/focus.ts"

const reloaded = () => {
  const registry = AtomRegistry.make()
  registry.mount(draftAtom("one"))
  return registry
}

beforeEach(() => sessionStorage.clear())

afterEach(() => {
  document.body.replaceChildren()
})

describe("what a reload keeps", () => {
  it("keeps an unsaved file edit and the version it started from", () => {
    const before = reloaded()
    before.set(editorTextAtom("one"), { text: "saved", base: "hash-1", path: "a.txt" })
    before.set(draftAtom("one"), "saved and more")
    before.set(draftAtom("one"), "saved and much more")

    const after = reloaded()
    expect(after.get(draftAtom("one"))).toBe("saved and much more")
    expect(after.get(draftBaseAtom("one"))).toBe("hash-1")
    expect(after.get(draftAtom("two"))).toBeUndefined()
  })

  it("forgets a file edit once it is saved or undone", () => {
    const before = reloaded()
    before.set(editorTextAtom("one"), { text: "saved", base: "hash-1", path: "a.txt" })
    before.set(draftAtom("one"), "more")
    before.set(draftAtom("one"), undefined)
    expect(reloaded().get(draftAtom("one"))).toBeUndefined()
  })

  it("forgets the edits of panels that closed", () => {
    const before = reloaded()
    before.set(draftAtom("one"), "more")
    before.set(draftAtom("gone"), "lost")
    before.set(keepComposersOfAtom, ["one"])
    const after = reloaded()
    expect(after.get(draftAtom("one"))).toBe("more")
    expect(after.get(draftAtom("gone"))).toBeUndefined()
  })

  it("keeps a Scratch note being written, and the sheet it was written in", () => {
    const before = AtomRegistry.make()
    before.set(scratchAtom, { stage: "note", title: "Note" })
    before.set(noteDraftAtom, "Remember the milk")
    const after = AtomRegistry.make()
    expect(after.get(scratchAtom)).toEqual({ stage: "note", title: "Note" })
    expect(after.get(noteDraftAtom)).toBe("Remember the milk")
    after.set(scratchAtom, null)
    after.set(noteDraftAtom, "")
    expect(AtomRegistry.make().get(scratchAtom)).toBeNull()
    expect(AtomRegistry.make().get(noteDraftAtom)).toBe("")
  })
})

describe("putting focus back", () => {
  const panel = (name: string) => {
    const frame = document.createElement("div")
    frame.setAttribute("data-panel", name)
    const field = document.createElement("textarea")
    field.value = "git status"
    frame.append(field)
    document.body.append(frame)
    return field
  }

  it("returns to the field that had it, with its cursor", () => {
    const field = panel("one")
    field.focus()
    field.setSelectionRange(4, 6)
    rememberFocus(sessionStorage, document.activeElement)
    document.body.replaceChildren()

    const back = panel("one")
    restoreFocus(sessionStorage)
    expect(document.activeElement).toBe(back)
    expect([back.selectionStart, back.selectionEnd]).toEqual([4, 6])
  })

  it("waits for a panel that draws a moment later", async () => {
    const field = panel("one")
    field.focus()
    rememberFocus(sessionStorage, document.activeElement)
    document.body.replaceChildren()

    restoreFocus(sessionStorage)
    const back = panel("one")
    await new Promise((resolve) => setTimeout(resolve, 20))
    expect(document.activeElement).toBe(back)
  })

  it("keeps nothing when focus wasn't in a field", () => {
    panel("one")
    const button = document.createElement("button")
    document.body.append(button)
    button.focus()
    rememberFocus(sessionStorage, document.activeElement)
    expect(sessionStorage.length).toBe(0)
  })
})
