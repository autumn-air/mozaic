import { describe, expect, it } from "vitest"
import { entersField, keepsFocus, type Pressed, pressed, stops } from "../src/renderer/keys.ts"

const none = { code: "", ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, isComposing: false }
const press = (key: string, mods: Partial<Pressed> = {}) => pressed({ ...none, key, ...mods })

describe("keys", () => {
  it("sends named and function keys with their modifiers", () => {
    expect(press("ArrowLeft", { ctrlKey: true })).toEqual({
      key: { _tag: "named", value: "left" },
      mods: { shift: false, alt: false, ctrl: true },
    })
    expect(press("F12")).toMatchObject({ key: { _tag: "function", value: 12 } })
    expect(press("F13")).toBeUndefined()
  })

  it("sends a control character as a key", () => {
    expect(press("c", { ctrlKey: true })).toMatchObject({ key: { _tag: "chr", value: "c" } })
  })

  it("edits the line the way Ghostty does on macOS", () => {
    expect(press("Backspace", { metaKey: true })).toEqual({ text: "\x15" })
    expect(press("ArrowLeft", { metaKey: true })).toEqual({ text: "\x01" })
    expect(press("ArrowRight", { metaKey: true })).toEqual({ text: "\x05" })
    expect(press("ArrowLeft", { altKey: true })).toEqual({ text: "\x1bb" })
    expect(press("ArrowRight", { altKey: true })).toEqual({ text: "\x1bf" })
    expect(press("ArrowLeft", { altKey: true, shiftKey: true })).toMatchObject({
      mods: { shift: true, alt: true, ctrl: false },
    })
  })

  it("leaves typing, composing, and Command shortcuts to the text input", () => {
    expect(press("a")).toBeUndefined()
    expect(press("å", { altKey: true })).toBeUndefined()
    expect(press("Enter", { isComposing: true })).toBeUndefined()
    expect(press("v", { metaKey: true })).toBeUndefined()
  })

  it("leaves focus where it is for ⌘ shortcuts, so ⌘C copies what's selected", () => {
    expect(keepsFocus({ ...none, key: "c", metaKey: true })).toBe(true)
    expect(keepsFocus({ ...none, key: "a" })).toBe(false)
  })

  it("opens the field whose prefix you type, however the layout types it, but not on a shortcut", () => {
    expect(entersField({ ...none, key: "@", shiftKey: true }, ["@"])).toBe("@")
    expect(entersField({ ...none, key: "@", altKey: true }, ["@"])).toBe("@")
    expect(entersField({ ...none, key: "@", metaKey: true }, ["@"])).toBeNull()
    expect(entersField({ ...none, key: "@", isComposing: true }, ["@"])).toBeNull()
    expect(entersField({ ...none, key: "2" }, ["@"])).toBeNull()
    expect(entersField({ ...none, key: "%" }, ["@", "%"])).toBe("%")
    expect(entersField({ ...none, key: "@" }, [])).toBeNull()
  })

  it("stops Claude with ⌘. and nothing else", () => {
    expect(stops({ ...none, key: ".", metaKey: true })).toBe(true)
    expect(stops({ ...none, key: ".", metaKey: true, shiftKey: true })).toBe(false)
    expect(stops({ ...none, key: "." })).toBe(false)
    expect(stops({ ...none, key: "Escape" })).toBe(false)
  })

  it("sends Option with a letter as Meta when Option is Meta", () => {
    expect(press("∫", { altKey: true, code: "KeyB" })).toBeUndefined()
    expect(pressed({ ...none, key: "∫", code: "KeyB", altKey: true }, true)).toEqual({ text: "\x1bb" })
    expect(pressed({ ...none, key: "˙", code: "Period", altKey: true }, true)).toEqual({ text: "\x1b." })
    expect(pressed({ ...none, key: "ArrowLeft", code: "ArrowLeft", altKey: true }, true)).toEqual({ text: "\x1bb" })
  })
})
