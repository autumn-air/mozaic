import type { Key, KeyName, Mods } from "../generated/mozaic_window.ts"

const named: Partial<Record<string, KeyName>> = {
  Enter: "enter",
  Tab: "tab",
  Backspace: "backspace",
  Escape: "escape",
  ArrowUp: "up",
  ArrowDown: "down",
  ArrowLeft: "left",
  ArrowRight: "right",
  Home: "home",
  End: "end",
  PageUp: "pageUp",
  PageDown: "pageDown",
  Insert: "insert",
  Delete: "delete",
}

const functionKey = /^F([1-9]|1[0-2])$/

const editing: Partial<Record<string, string>> = {
  "Meta+Backspace": "\x15",
  "Meta+ArrowLeft": "\x01",
  "Meta+ArrowRight": "\x05",
  "Alt+ArrowLeft": "\x1bb",
  "Alt+ArrowRight": "\x1bf",
}

export type Pressed = Pick<
  KeyboardEvent,
  "key" | "code" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey" | "isComposing"
>

export type Typed = { readonly key: Key; readonly mods: Mods } | { readonly text: string }

const chord = (event: Pressed) =>
  [event.ctrlKey && "Control", event.altKey && "Alt", event.shiftKey && "Shift", event.metaKey && "Meta", event.key]
    .filter(Boolean)
    .join("+")

export const stops = (event: Pressed) => chord(event) === "Meta+."

export const keepsFocus = (event: Pressed) => event.metaKey

export const entersField = (event: Pressed, prefixes: readonly string[]) =>
  !event.ctrlKey && !event.metaKey && !event.isComposing && prefixes.includes(event.key) ? event.key : null

export const entersSearch = (event: Pressed) =>
  event.key === "?" && !event.ctrlKey && !event.metaKey && !event.isComposing

const PUNCTUATION: Partial<Record<string, readonly [string, string]>> = {
  Period: [".", ">"],
  Comma: [",", "<"],
  Slash: ["/", "?"],
  Minus: ["-", "_"],
  Equal: ["=", "+"],
  Semicolon: [";", ":"],
  Quote: ["'", '"'],
  BracketLeft: ["[", "{"],
  BracketRight: ["]", "}"],
  Backquote: ["`", "~"],
  Backslash: ["\\", "|"],
}

const baseOf = ({ code, shiftKey }: Pressed) => {
  const letter = /^Key([A-Z])$/.exec(code)?.[1]
  if (letter) return shiftKey ? letter : letter.toLowerCase()
  const digit = /^Digit([0-9])$/.exec(code)?.[1]
  if (digit) return digit
  return PUNCTUATION[code]?.[shiftKey ? 1 : 0]
}

export const plainKeyOf = (code: string) =>
  /^Key([A-Z])$/.exec(code)?.[1] ?? /^Digit([0-9])$/.exec(code)?.[1] ?? PUNCTUATION[code]?.[0]

export const pressed = (event: Pressed, optionAsMeta = false): Typed | undefined => {
  if (event.isComposing) return undefined
  const text = editing[chord(event)]
  if (text) return { text }
  if (event.metaKey) return undefined
  if (optionAsMeta && event.altKey && !event.ctrlKey) {
    const base = baseOf(event)
    if (base) return { text: `\x1b${base}` }
  }
  const mods = { shift: event.shiftKey, alt: event.altKey, ctrl: event.ctrlKey }
  const name = named[event.key]
  if (name) return { key: { _tag: "named", value: name }, mods }
  const number = functionKey.exec(event.key)?.[1]
  if (number) return { key: { _tag: "function", value: Number(number) }, mods }
  if (event.ctrlKey && [...event.key].length === 1) return { key: { _tag: "chr", value: event.key }, mods }
  return undefined
}
