// @vitest-environment jsdom
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { act, type ReactNode } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it, vi } from "vitest"
import { Card } from "../src/renderer/kit/Card.tsx"
import { Tabs } from "../src/renderer/kit/Tabs.tsx"

const roots: Root[] = []

afterEach(() => {
  for (const root of roots.splice(0)) act(() => root.unmount())
  document.body.innerHTML = ""
})

const drawn = (element: ReactNode) => {
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  roots.push(root)
  act(() => root.render(element))
  return { host, root }
}

describe("a card", () => {
  it("is a named section with a head, its end, and a body", () => {
    const { host } = drawn(
      <Card label="Review" head={<b>Review</b>} end={<span>2 comments</span>}>
        <p>Looks good.</p>
      </Card>,
    )
    const card = host.querySelector("section.kit-card")
    expect(card?.getAttribute("aria-label")).toBe("Review")
    expect(card?.querySelector(":scope > header.kit-card-head > b")?.textContent).toBe("Review")
    expect(card?.querySelector(":scope > header > .kit-card-end")?.textContent).toBe("2 comments")
    expect(card?.querySelector(":scope > .kit-card-body > p")?.textContent).toBe("Looks good.")
    expect(card?.className).toBe("kit-card")
  })

  it("leaves out a head or a body it doesn't have", () => {
    const { host } = drawn(
      <>
        <Card head={<b>Only a head</b>} />
        <Card>
          <p>Only a body</p>
        </Card>
      </>,
    )
    const [headed, bodied] = host.querySelectorAll("section.kit-card")
    expect(headed?.querySelector(".kit-card-body")).toBeNull()
    expect(bodied?.querySelector(".kit-card-head")).toBeNull()
  })

  it("is tinted by a palette color and keeps its place's class", () => {
    const { host } = drawn(<Card color="purple" className="file" head="src/app.ts" />)
    const card = host.querySelector<HTMLElement>("section.kit-card")
    expect(card?.className).toBe("kit-card tinted file")
    expect(card?.style.getPropertyValue("--c")).toBe("var(--purple)")
  })
})

const LOOKS = [
  { value: "a", label: "Overview" },
  { value: "b", label: "Log" },
  { value: "c", label: "For agents" },
]

const tabbed = (props: Partial<Parameters<typeof Tabs>[0]> = {}) => {
  const chosen = vi.fn()
  const { host } = drawn(<Tabs label="Pages" tabs={LOOKS} chosen="a" onChoose={chosen} {...props} />)
  const list = host.querySelector<HTMLElement>("[role=tablist]")
  const tabs = [...host.querySelectorAll<HTMLButtonElement>("[role=tab]")]
  return { chosen, list, tabs }
}

const pressed = (target: Element | undefined, key: string) =>
  act(() => {
    target?.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true }))
  })

describe("tabs", () => {
  it("are a named list where only the chosen tab takes Tab", () => {
    const { list, tabs } = tabbed({ idOf: (value) => `page-${value}` })
    expect(list?.getAttribute("aria-label")).toBe("Pages")
    expect(list?.className).toBe("kit-tabs")
    expect(tabs.map((tab) => tab.getAttribute("aria-selected"))).toEqual(["true", "false", "false"])
    expect(tabs.map((tab) => tab.tabIndex)).toEqual([0, -1, -1])
    expect(tabs.map((tab) => tab.id)).toEqual(["page-a", "page-b", "page-c"])
    expect(tabs.every((tab) => tab.type === "button")).toBe(true)
  })

  it("choose with a click", () => {
    const { chosen, tabs } = tabbed()
    act(() => tabs[2]?.click())
    expect(chosen).toHaveBeenCalledWith("c")
  })

  it("move along with the arrows, wrapping at the ends, and jump with Home and End", () => {
    const { chosen, tabs } = tabbed()
    pressed(tabs[0], "ArrowRight")
    expect(chosen).toHaveBeenLastCalledWith("b")
    expect(document.activeElement).toBe(tabs[1])
    pressed(tabs[0], "ArrowLeft")
    expect(chosen).toHaveBeenLastCalledWith("c")
    pressed(tabs[0], "End")
    expect(chosen).toHaveBeenLastCalledWith("c")
    pressed(tabs[0], "Home")
    expect(chosen).toHaveBeenLastCalledWith("a")
    pressed(tabs[0], "ArrowDown")
    expect(chosen).toHaveBeenCalledTimes(4)
  })

  it("stand in a column, moved with Up and Down, when they're vertical", () => {
    const { chosen, list, tabs } = tabbed({ vertical: true })
    expect(list?.getAttribute("aria-orientation")).toBe("vertical")
    expect(list?.className).toBe("kit-tabs vertical")
    pressed(tabs[0], "ArrowDown")
    expect(chosen).toHaveBeenLastCalledWith("b")
    pressed(tabs[0], "ArrowRight")
    expect(chosen).toHaveBeenCalledTimes(1)
  })

  it("can have none chosen, and then the first takes Tab", () => {
    const { tabs } = tabbed({ chosen: null })
    expect(tabs.map((tab) => tab.getAttribute("aria-selected"))).toEqual(["false", "false", "false"])
    expect(tabs.map((tab) => tab.tabIndex)).toEqual([0, -1, -1])
  })
})

describe("the card's and tabs' styles", () => {
  const read = (file: string) => readFileSync(join(import.meta.dirname, "../src/renderer/styles", file), "utf8")

  it("are the kit's, and Settings' own tab rules are gone", () => {
    expect(read("kit/card.css")).toContain(".kit-card {")
    expect(read("kit/tabs.css")).toContain(".kit-tabs.vertical {")
    expect(read("base.css")).not.toMatch(/\n\.settings-tab \{/)
  })
})
