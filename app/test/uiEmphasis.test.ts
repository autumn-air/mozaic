// @vitest-environment jsdom
import { RegistryContext } from "@effect/atom-react"
import { AtomRegistry } from "effect/reactivity"
import { act, createElement } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest"
import type { Action, Block, Entry } from "../src/generated/mozaic_ui.ts"
import { Connection } from "../src/renderer/connection.ts"
import { KitBlocks } from "../src/renderer/KitBlocks.tsx"

const channels: MessageChannel[] = []
const roots: Root[] = []

beforeAll(() => {
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  )
})

afterEach(() => {
  for (const root of roots.splice(0)) act(() => root.unmount())
  for (const channel of channels.splice(0)) {
    channel.port1.close()
    channel.port2.close()
  }
  document.body.innerHTML = ""
})

const drawn = (blocks: readonly Block[]) => {
  const channel = new MessageChannel()
  channels.push(channel)
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  roots.push(root)
  const kit = createElement(KitBlocks, { connection: new Connection(channel.port1), stream: "app:x", pkg: "x", blocks })
  act(() => root.render(createElement(RegistryContext.Provider, { value: AtomRegistry.make() }, kit)))
  return host
}

const action = (label: string, more: Partial<Action> = {}): Action => ({
  label,
  request: "do",
  payload: "{}",
  strm: null,
  confirm: null,
  emphasis: null,
  icon: null,
  hint: null,
  ...more,
})

const entry = (label: string, shortcut: string | null): Entry => ({
  label,
  description: null,
  current: false,
  does: { _tag: "copy", value: label },
  fold: null,
  shortcut,
})

describe("an action's emphasis and icon", () => {
  it("draws an action in its emphasis, secondary when it says none, with its icon before the label", () => {
    const host = drawn([
      { _tag: "action", ...action("Delete", { emphasis: "danger", icon: "copy" }) },
      { _tag: "action", ...action("Later") },
      { _tag: "action", ...action("Odd", { icon: "no-such-icon" }) },
    ])
    const [danger, plain, odd] = host.querySelectorAll<HTMLButtonElement>("button.kit-button")
    expect(danger?.className).toContain("danger")
    expect(danger?.querySelector(".kit-button-icon svg[data-icon=copy]")).not.toBeNull()
    expect(danger?.textContent).toBe("Delete")
    expect(plain?.className).toContain("secondary")
    expect(plain?.querySelector(".kit-button-icon")).toBeNull()
    expect(odd?.querySelector(".kit-button-icon")).toBeNull()
    expect(odd?.textContent).toBe("Odd")
  })

  it("draws a primary block filled unless it asks for another emphasis", () => {
    const host = drawn([
      { _tag: "primary", ...action("Merge") },
      { _tag: "primary", ...action("Skip", { emphasis: "quiet" }) },
    ])
    const [merge, skip] = host.querySelectorAll<HTMLButtonElement>("button.kit-button")
    expect(merge?.className).toContain("primary")
    expect(skip?.className).toContain("quiet")
  })

  it("draws a header's buttons in their emphasis", () => {
    const host = drawn([
      {
        _tag: "header",
        title: "A pull request",
        subtitle: null,
        description: null,
        glyph: null,
        color: null,
        icon: null,
        badges: [],
        primary: action("Merge"),
        actions: [action("Close", { emphasis: "danger" })],
        menu: [],
        rename: null,
      },
    ])
    const labelled = (name: string) =>
      [...host.querySelectorAll<HTMLButtonElement>("button.kit-button")].find((each) => each.textContent === name)
    expect(labelled("Merge")?.className).toContain("primary")
    expect(labelled("Close")?.className).toContain("danger")
  })
})

describe("a caption", () => {
  it("is a small muted line of its own", () => {
    const host = drawn([{ _tag: "caption", value: "Taken on Tuesday" }])
    const caption = host.querySelector("p.kit-caption")
    expect(caption?.textContent).toBe("Taken on Tuesday")
  })
})

describe("a menu entry's shortcut", () => {
  it("shows at the entry's end in a menu block", () => {
    const host = drawn([
      {
        _tag: "menu",
        text: "Open",
        detail: null,
        tone: null,
        menu: [entry("Find", "⌘F"), entry("Copy", null)],
        more: null,
        popover: null,
        placing: null,
      },
    ])
    const trigger = host.querySelector<HTMLButtonElement>("button")
    act(() => trigger?.click())
    const shortcuts = [...document.querySelectorAll("kbd.kit-menu-shortcut")].map((each) => each.textContent)
    expect(shortcuts).toEqual(["⌘F"])
  })
})
