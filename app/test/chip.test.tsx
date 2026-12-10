// @vitest-environment jsdom
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { act, type ReactNode } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it, vi } from "vitest"
import { Badge, badgesOf } from "../src/renderer/kit/Badge.tsx"
import { Chip } from "../src/renderer/kit/Chip.tsx"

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
  const first = host.firstElementChild
  if (!(first instanceof HTMLElement)) throw new Error("nothing drawn")
  return first
}

describe("a badge", () => {
  it("says a state in its tone, its words in a tip for when they're cut", () => {
    const badge = drawn(<Badge text="Failing" tone="bad" />)
    expect(badge.tagName).toBe("SPAN")
    expect(badge.className).toBe("kit-badge bad")
    expect(badge.textContent).toBe("Failing")
    expect(badge.getAttribute("data-tip")).toBe("Failing")
  })

  it("takes a palette color for a kind, which a tone wins over", () => {
    const kind = drawn(<Badge text="Customized" color="purple" />)
    expect(kind.className).toBe("kit-badge")
    expect(kind.style.getPropertyValue("--c")).toBe("var(--purple)")
    const toned = drawn(<Badge text="Customized" tone="warn" color="purple" />)
    expect(toned.style.getPropertyValue("--c")).toBe("")
  })

  it("draws an icon before its words, hidden from screen readers, and keeps its place's class", () => {
    const badge = drawn(<Badge text="answering…" tone="idle" icon="💬" className="thread-chip" role="status" />)
    expect(badge.className).toBe("kit-badge idle thread-chip")
    expect(badge.getAttribute("role")).toBe("status")
    expect(badge.querySelector(".kit-badge-icon")?.getAttribute("aria-hidden")).toBe("true")
    expect(badge.textContent).toBe("💬answering…")
  })

  it("draws a block's badges in order", () => {
    const host = drawn(
      <p>
        {badgesOf([
          { text: "One", tone: "ok", color: null },
          { text: "Two", tone: null, color: "blue" },
        ])}
      </p>,
    )
    expect([...host.querySelectorAll(".kit-badge")].map((each) => each.textContent)).toEqual(["One", "Two"])
  })
})

describe("a chip", () => {
  it("is a thing on its own, in the accent when it's attached", () => {
    const chip = drawn(<Chip label="Selected lines" tone="accent" />)
    expect(chip.tagName).toBe("SPAN")
    expect(chip.className).toBe("kit-chip accent")
    expect(chip.querySelector(".kit-chip-label")?.textContent).toBe("Selected lines")
    expect(chip.querySelector("button")).toBeNull()
  })

  it("is one button when it's pressed to choose, with a count in its tone", () => {
    const chosen = vi.fn()
    const chip = drawn(<Chip label="Failing" count={3} tone="bad" pressed={false} onClick={chosen} />)
    expect(chip.tagName).toBe("BUTTON")
    expect(chip.getAttribute("type")).toBe("button")
    expect(chip.getAttribute("aria-pressed")).toBe("false")
    expect(chip.className).toBe("kit-chip bad")
    expect(chip.querySelector("b.kit-chip-count")?.textContent).toBe("3")
    act(() => chip.click())
    expect(chosen).toHaveBeenCalledOnce()
  })

  it("has a × that names what it removes, and opens from the rest when it can", () => {
    const opened = vi.fn()
    const removed = vi.fn()
    const chip = drawn(
      <Chip
        label="Screenshot"
        leading={<img alt="" src="blob:1" />}
        openLabel="Screenshot. Show full size"
        onClick={opened}
        onRemove={removed}
        removeLabel="Remove Screenshot"
      />,
    )
    expect(chip.tagName).toBe("SPAN")
    const open = chip.querySelector<HTMLButtonElement>("button.kit-chip-open")
    const remove = chip.querySelector<HTMLButtonElement>("button.kit-chip-remove")
    expect(open?.getAttribute("aria-label")).toBe("Screenshot. Show full size")
    expect(open?.querySelector("img")).not.toBeNull()
    expect(remove?.getAttribute("aria-label")).toBe("Remove Screenshot")
    expect(remove?.getAttribute("data-tip")).toBe("Remove Screenshot")
    expect(remove?.textContent).toBe("×")
    act(() => open?.click())
    act(() => remove?.click())
    expect(opened).toHaveBeenCalledOnce()
    expect(removed).toHaveBeenCalledOnce()
  })

  it("keeps its × while it can't be opened", () => {
    const chip = drawn(
      <Chip label="Gone" onClick={() => undefined} disabled onRemove={() => undefined} removeLabel="Remove Gone" />,
    )
    expect(chip.querySelector<HTMLButtonElement>(".kit-chip-open")?.disabled).toBe(true)
    expect(chip.querySelector<HTMLButtonElement>(".kit-chip-remove")?.disabled).toBe(false)
  })
})

describe("the chip's and badge's styles", () => {
  const read = (file: string) => readFileSync(join(import.meta.dirname, "../src/renderer/styles", file), "utf8")

  it("are the kit's, and the old chips' rules are gone", () => {
    expect(read("kit/chip.css")).toContain(".kit-chip {")
    expect(read("kit/badge.css")).toContain(".kit-badge {")
    const base = read("base.css")
    for (const gone of [".context-chip {", ".filter-chip {", ".branch-chip {", ".type-tag {", ".chip-thumb {"])
      expect(base).not.toContain(gone)
    expect(read("threads.css")).not.toContain(".thread-chip {")
  })
})
