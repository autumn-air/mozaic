// @vitest-environment jsdom
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { act, createElement, type ReactNode } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest"
import { Menu, MenuGroup, MenuItem, MenuSeparator } from "../src/renderer/kit/Menu.tsx"
import { FILTER_PAST, matches } from "../src/renderer/kit/menuFilter.ts"
import { steppedItem } from "../src/renderer/menuKeys.ts"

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
  document.body.innerHTML = ""
})

const THINGS = { label: "Things", placed: { inline: {} }, onClose: () => undefined } as Parameters<typeof Menu>[0]

const drawn = (children: ReactNode) => {
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  roots.push(root)
  act(() => root.render(createElement(Menu, THINGS, children)))
  return host
}

const items = (count: number, onClick = () => undefined) =>
  Array.from({ length: count }, (_, at) =>
    createElement(MenuItem, { key: at, label: at === 0 ? "Apple" : `Thing ${at}`, onClick }),
  )

const labels = (host: HTMLElement) => [...host.querySelectorAll(".kit-menu-name")].map((each) => each.textContent)

const typed = (field: HTMLInputElement, text: string) =>
  act(() => {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
    set?.call(field, text)
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })

describe("a menu's item", () => {
  it("always keeps the icon column, empty when it has no icon", () => {
    const host = drawn(createElement(MenuItem, { label: "Rename…" }))
    const item = host.querySelector("button")
    expect(item?.getAttribute("role")).toBe("menuitem")
    expect(item?.type).toBe("button")
    expect(item?.querySelector(".kit-menu-icon")?.getAttribute("aria-hidden")).toBe("true")
    expect(item?.querySelector(".kit-menu-icon")?.childElementCount).toBe(0)
  })

  it("draws its icon, detail, value, and shortcut", () => {
    const host = drawn(
      createElement(MenuItem, { label: "Copy", icon: "list", detail: "As context", value: "home", shortcut: "⌘C" }),
    )
    const item = host.querySelector("button")
    expect(item?.querySelector(".kit-menu-icon svg[data-icon=list]")).not.toBeNull()
    expect(item?.querySelector(".kit-menu-name")?.textContent).toBe("Copy")
    expect(item?.querySelector(".kit-menu-detail")?.textContent).toBe("As context")
    expect(item?.querySelector(".kit-menu-value")?.textContent).toBe("home")
    expect(item?.querySelector("kbd.kit-menu-shortcut")?.textContent).toBe("⌘C")
  })

  it("shows a check in the icon column when it's the chosen one", () => {
    const host = drawn([
      createElement(MenuItem, { key: "a", label: "Newest first", checked: true }),
      createElement(MenuItem, { key: "b", label: "Oldest first", checked: false }),
      createElement(MenuItem, { key: "c", label: "Bold", checked: true, checkbox: true }),
    ])
    const [newest, oldest, bold] = host.querySelectorAll("button")
    expect(newest?.getAttribute("role")).toBe("menuitemradio")
    expect(newest?.getAttribute("aria-checked")).toBe("true")
    expect(newest?.querySelector(".kit-menu-icon")?.textContent).toBe("✓")
    expect(oldest?.getAttribute("aria-checked")).toBe("false")
    expect(oldest?.querySelector(".kit-menu-icon")?.textContent).toBe("")
    expect(bold?.getAttribute("role")).toBe("menuitemcheckbox")
  })

  it("opens a submenu with a chevron and says so", () => {
    const host = drawn(createElement(MenuItem, { label: "Dock in", submenu: true, "aria-expanded": false }))
    const item = host.querySelector("button")
    expect(item?.getAttribute("aria-haspopup")).toBe("menu")
    expect(item?.querySelector(".kit-menu-chevron svg")).not.toBeNull()
    expect(item?.textContent).toBe("Dock in")
  })

  it("is marked active for a menu that moves without focus", () => {
    const host = drawn(createElement(MenuItem, { label: "Paste", active: true, tabIndex: -1 }))
    expect(host.querySelector("button")?.className).toBe("kit-menu-item active")
  })

  it("shows its title as a tip, not the system's", () => {
    const host = drawn(createElement(MenuItem, { label: "Dark", title: "The dark theme with blue accents" }))
    const item = host.querySelector("button")
    expect(item?.getAttribute("data-tip")).toBe("The dark theme with blue accents")
    expect(item?.hasAttribute("title")).toBe(false)
  })
})

describe("a menu's filter", () => {
  it("appears only past twelve items", () => {
    expect(FILTER_PAST).toBe(12)
    expect(drawn(items(12)).querySelector("input.kit-menu-filter")).toBeNull()
    expect(drawn(items(13)).querySelector("input.kit-menu-filter")).not.toBeNull()
  })

  it("matches a label or detail in any case, and anything when empty", () => {
    expect(matches("", "Apple")).toBe(true)
    expect(matches("PP", "Apple")).toBe(true)
    expect(matches("ctx", "Copy", "as ctx")).toBe(true)
    expect(matches("pear", "Apple", null)).toBe(false)
  })

  it("keeps only the items that match, hiding groups and lines while it filters", () => {
    const host = drawn([
      createElement(MenuGroup, { key: "group", label: "Fruit" }),
      ...items(13),
      createElement(MenuSeparator, { key: "line" }),
    ])
    const field = host.querySelector<HTMLInputElement>("input.kit-menu-filter")
    if (!field) throw new Error("no filter")
    expect(document.activeElement).toBe(field)
    typed(field, "app")
    expect(labels(host)).toEqual(["Apple"])
    expect(host.querySelector(".kit-menu-group")).toBeNull()
    expect(host.querySelector("hr")).toBeNull()
    typed(field, "nothing like it")
    expect(labels(host)).toEqual([])
    expect(host.querySelector(".kit-menu-empty")?.textContent).toBe("No matches")
  })

  it("chooses the first match on Enter", () => {
    const chosen = vi.fn()
    const host = drawn(items(13, chosen))
    const field = host.querySelector<HTMLInputElement>("input.kit-menu-filter")
    if (!field) throw new Error("no filter")
    typed(field, "thing 4")
    act(() => {
      field.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))
    })
    expect(chosen).toHaveBeenCalledTimes(1)
  })
})

describe("a menu's keys", () => {
  it("go up from the filter to the last item", () => {
    expect(steppedItem("ArrowUp", -1, 3)).toBe(2)
    expect(steppedItem("ArrowDown", -1, 3)).toBe(0)
  })
})

describe("the menu's styles", () => {
  const styles = (name: string) => readFileSync(join(import.meta.dirname, "../src/renderer/styles", name), "utf8")

  it("are one box and one row for every menu, the old ones gone", () => {
    const css = styles("kit/menu.css")
    expect(css).toContain(".kit-menu {")
    expect(css).toContain(".kit-menu-item {")
    expect(css).toMatch(/\.kit-menu-icon \{[^}]*width: 16px;/)
    const base = styles("base.css")
    for (const old of [".option-menu", ".option-choice", ".text-menu", ".canvas-menu", ".floating-menu"])
      expect(base).not.toContain(old)
  })
})
