// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it } from "vitest"
import type { Entry } from "../src/renderer/commands.ts"
import { PaletteRow } from "../src/renderer/PaletteRow.tsx"

const roots: Root[] = []

afterEach(() => {
  for (const root of roots.splice(0)) act(() => root.unmount())
  document.body.innerHTML = ""
})

const entry = (shortcut?: string | null): Entry => ({
  key: "choice/x/y/0",
  group: "Recent",
  label: "Copy word",
  detail: "Copies a word",
  shortcut,
  run: () => undefined,
})

const drawn = (shown: Entry) => {
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  roots.push(root)
  act(() =>
    root.render(
      <PaletteRow id="row" entry={shown} selected={false} onHover={() => undefined} onRun={() => undefined} />,
    ),
  )
  return host
}

describe("a command palette row", () => {
  it("shows the keys of an entry that has a shortcut, at its end", () => {
    const row = drawn(entry("⌃⌥⌘E")).querySelector("button")
    expect(row?.lastElementChild?.tagName).toBe("KBD")
    expect(row?.querySelector("kbd")?.textContent).toBe("⌃⌥⌘E")
  })

  it("shows no keys for an entry without one", () => {
    expect(drawn(entry(null)).querySelector("kbd")).toBeNull()
    expect(drawn(entry()).querySelector("kbd")).toBeNull()
  })
})
