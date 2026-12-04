// @vitest-environment jsdom
import { act, createElement } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it } from "vitest"
import type { Item } from "../src/generated/mozaic_ui.ts"
import { railLabel } from "../src/renderer/apps.ts"
import { RailIcon } from "../src/renderer/Sidebar.tsx"

const roots: Root[] = []

afterEach(() => {
  for (const root of roots.splice(0)) act(() => root.unmount())
})

const status = (text: string, tone: Item["tone"], detail: string): Item => ({
  text,
  detail,
  tone,
  menu: [],
  more: null,
  placing: null,
})

const drawn = (item: { title: string; icon: string; badge?: number; status?: Item }) => {
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
  const host = document.createElement("button")
  const root = createRoot(host)
  roots.push(root)
  act(() => root.render(createElement(RailIcon, { item })))
  return host
}

const READ_OUT = "Claude usage: 5-hour limit 78%, resets 2:30pm; weekly limit 28%, resets Mon 9:00am"

describe("a rail button's status", () => {
  it("draws its text in its tone in place of the badge", () => {
    const usage = drawn({ title: "Claude usage", icon: "claude", badge: 3, status: status("78%", "warn", READ_OUT) })
    const shown = usage.querySelector(".rail-status")
    expect(shown?.textContent).toBe("78%")
    expect(shown?.classList.contains("warn")).toBe(true)
    expect(usage.querySelector(".rail-badge")).toBeNull()
    const grey = drawn({ title: "Claude usage", icon: "claude", status: status("41%", null, READ_OUT) })
    expect(grey.querySelector(".rail-status")?.className).toBe("rail-status idle")
  })

  it("shows only the icon, or the badge, while its text is empty", () => {
    const empty = drawn({
      title: "Claude usage",
      icon: "claude",
      status: status("", null, "Claude usage: no reading yet"),
    })
    expect(empty.querySelector(".rail-status")).toBeNull()
    const badged = drawn({ title: "Inbox", icon: "bell", badge: 2, status: status("", null, "Inbox") })
    expect(badged.querySelector(".rail-badge")?.textContent).toBe("2")
  })

  it("is read out and shown on hover by its detail, or else by the title and badge", () => {
    expect(railLabel({ title: "Claude usage", status: status("78%", "warn", READ_OUT) })).toBe(READ_OUT)
    expect(railLabel({ title: "Inbox", badge: 2 })).toBe("Inbox, 2")
    expect(railLabel({ title: "Inbox", badge: 0 })).toBe("Inbox")
  })
})
