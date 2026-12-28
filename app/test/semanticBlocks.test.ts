// @vitest-environment jsdom
import { RegistryContext } from "@effect/atom-react"
import { AtomRegistry } from "effect/reactivity"
import { act, createElement } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it } from "vitest"
import type { Block } from "../src/generated/mozaic_ui.ts"
import { excerptLines, placeOf } from "../src/renderer/codePlaces.ts"
import { Connection } from "../src/renderer/connection.ts"
import { KitBlocks } from "../src/renderer/KitBlocks.tsx"

const channels: MessageChannel[] = []
const roots: Root[] = []

afterEach(() => {
  for (const root of roots.splice(0)) act(() => root.unmount())
  for (const channel of channels.splice(0)) {
    channel.port1.close()
    channel.port2.close()
  }
})

const drawn = (blocks: readonly Block[]) => {
  const channel = new MessageChannel()
  channels.push(channel)
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  roots.push(root)
  const kit = createElement(KitBlocks, {
    connection: new Connection(channel.port1),
    stream: "panel:sketch",
    pkg: "mozaic:sketch",
    blocks,
  })
  act(() => root.render(createElement(RegistryContext.Provider, { value: AtomRegistry.make() }, kit)))
  return host
}

const text = (value: string): Block => ({ _tag: "text", value })

describe("a stats row", () => {
  it("draws each stat's value over its label, with its change and tone", () => {
    const host = drawn([
      {
        _tag: "stats",
        value: [
          { label: "Files", value: "15", change: null, tone: null, trend: null },
          { label: "Lines", value: "+1,088", change: "−7", tone: "ok", trend: null },
        ],
      },
    ])
    const stats = [...host.querySelectorAll(".kit-stat")]
    expect(stats.map((stat) => stat.querySelector("dt")?.textContent)).toEqual(["Files", "Lines"])
    expect(stats.map((stat) => stat.querySelector(".kit-stat-value")?.textContent)).toEqual(["15", "+1,088−7"])
    expect(stats[1]?.querySelector(".kit-stat-value")?.getAttribute("data-tone")).toBe("ok")
  })
})

describe("an excerpt", () => {
  it("numbers its lines from the first and names its file from home", () => {
    expect(excerptLines("a\nb\nc", 41)).toEqual(["41", "42", "43"])
    expect(placeOf("/Users/me/w/src/upload.ts", "/Users/me")).toEqual({ name: "upload.ts", folder: "~/w/src" })
  })

  it("says what its lines do over the file's name and its numbered code", () => {
    const host = drawn([
      {
        _tag: "excerpt",
        path: "/w/src/upload.ts",
        firstLine: 41,
        code: "if (dropped) {\n  retry()\n}",
        language: "typescript",
        says: "It retries once.",
      },
    ])
    expect(host.querySelector(".kit-excerpt-says")?.textContent).toBe("It retries once.")
    expect(host.querySelector(".kit-excerpt-head")?.getAttribute("aria-label")).toBe("Open upload.ts at line 41")
    expect(host.querySelector(".kit-excerpt-lines")?.textContent).toBe("41\n42\n43")
  })
})

describe("a group", () => {
  it("lays out the blocks it holds in its arrangement and the rest after it", () => {
    const host = drawn([{ _tag: "group", holds: 2, arrangement: "grid" }, text("one"), text("two"), text("after")])
    const group = host.querySelector(".kit-group")
    expect(group?.getAttribute("data-arrangement")).toBe("grid")
    expect(group?.textContent).toBe("onetwo")
    expect(group?.nextElementSibling?.textContent).toBe("after")
  })

  it("holds a card with what the card holds", () => {
    const host = drawn([
      { _tag: "group", holds: 3, arrangement: "row" },
      {
        _tag: "card",
        holds: 1,
        person: null,
        title: "A",
        path: null,
        said: null,
        badges: [],
        label: null,
        color: null,
        actions: [],
        rail: false,
        priority: null,
      },
      text("in A"),
      text("beside A"),
    ])
    const group = host.querySelector(".kit-group")
    expect(group?.children.length).toBe(2)
  })
})

describe("a numbered checklist", () => {
  it("numbers each check in order", () => {
    const host = drawn([
      {
        _tag: "checklist",
        checks: [
          { tone: "ok", label: "Build", detail: null, chips: [] },
          { tone: "idle", label: "Ship", detail: null, chips: [] },
        ],
        numbered: true,
      },
    ])
    expect(host.querySelector(".kit-checklist")?.tagName).toBe("OL")
  })
})

describe("a check with a chip", () => {
  const checklist = (chips: string[]): Block => ({
    _tag: "checklist",
    checks: [{ tone: "warn", label: "PR made", detail: "#7 on GitHub · 2 comments", chips }],
    numbered: true,
  })

  it("keeps its detail out of the chip's column, under the title", () => {
    const host = drawn([checklist(["Changes asked"])])
    const check = host.querySelector(".kit-check")
    const detail = host.querySelector(".kit-check-detail")
    expect(detail?.parentElement).toBe(check)
    expect(detail?.closest(".kit-check-chips")).toBeNull()
    expect(check?.getAttribute("data-chips")).toBe("true")
    expect(host.querySelector(".kit-check-chips")?.textContent).toBe("Changes asked")
  })

  it("marks no chips when there are none", () => {
    const host = drawn([checklist([])])
    expect(host.querySelector(".kit-check")?.hasAttribute("data-chips")).toBe(false)
  })
})

describe("an options block", () => {
  const card = (value: string, label: string) => ({ value, label, says: null, pros: [], cons: [], picture: null })
  const options = (): Block => ({
    _tag: "options",
    label: "Where",
    options: [{ ...card("a", "Banner"), says: "Over the sketch.", pros: ["Seen"], cons: ["Busy"] }, card("b", "Reply")],
    recommended: "a",
    built: "b",
    chosen: "a",
    sent: { request: "choose", payload: "{}" },
  })

  it("draws each choice as a card with a radio, marking the recommended and built ones", () => {
    const host = drawn([options()])
    expect(host.querySelector(".kit-options legend")?.textContent).toBe("Where")
    const radios = [...host.querySelectorAll<HTMLInputElement>('input[type="radio"]')]
    expect(radios.map((radio) => radio.checked)).toEqual([true, false])
    const cards = [...host.querySelectorAll(".kit-option")]
    expect(cards[0]?.textContent).toContain("Recommended")
    expect(cards[1]?.textContent).toContain("Built")
    expect(host.querySelector(".kit-option-says")?.textContent).toBe("Over the sketch.")
    expect(host.querySelector(".kit-option-reasons.pro")?.textContent).toBe("✓Seen")
    expect(host.querySelector(".kit-option-reasons.con")?.textContent).toBe("✕Busy")
  })

  it("picks a card when it's clicked", () => {
    const host = drawn([options()])
    const radios = () => [...host.querySelectorAll<HTMLInputElement>('input[type="radio"]')]
    act(() => host.querySelectorAll<HTMLElement>(".kit-option")[1]?.click())
    expect(radios().map((radio) => radio.checked)).toEqual([false, true])
  })
})
