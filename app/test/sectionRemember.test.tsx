// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { describe, expect, it } from "vitest"
import type { SectionHeading } from "../src/generated/mozaic_ui.ts"
import { SectionView } from "../src/renderer/SectionView.tsx"
import { sectionOccurrence, sectionRole } from "../src/renderer/section.ts"

const heading = (title: string, remember: boolean | null): SectionHeading => ({
  title,
  rename: null,
  count: null,
  folds: 1,
  closed: null,
  sort: null,
  actions: [],
  priority: null,
  remember,
  check: null,
})

const drawn = (pkg: string, section: SectionHeading, stream = "s", occurrence = 0) => {
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  act(() =>
    root.render(
      <SectionView
        connection={null as never}
        stream={stream}
        pkg={pkg}
        onProblem={() => {}}
        pending={undefined}
        onAct={() => {}}
        section={section}
        occurrence={occurrence}
        role={sectionRole(0)}
        folded
        onChoose={() => {}}
      >
        {[<p key="body">body</p>]}
      </SectionView>,
    ),
  )
  return { host, unmount: () => act(() => root.unmount()) }
}

const toggle = (host: HTMLElement) => host.querySelector("button.kit-section-toggle") as HTMLButtonElement

describe("a section heading that remembers its fold", () => {
  it("is still folded after it is drawn again, when remember is true", () => {
    const first = drawn("mozaic:remembering", heading("Your extensions", true))
    expect(first.host.textContent).toContain("body")
    act(() => toggle(first.host).click())
    expect(first.host.textContent).not.toContain("body")
    first.unmount()
    const second = drawn("mozaic:remembering", heading("Your extensions", true), "elsewhere")
    expect(toggle(second.host).getAttribute("aria-expanded")).toBe("false")
    expect(second.host.textContent).not.toContain("body")
  })

  it("is kept for the same panel when remember is left out, and starts open in another panel", () => {
    const first = drawn("mozaic:forgetting", heading("Your extensions", null), "panel-one")
    act(() => toggle(first.host).click())
    expect(first.host.textContent).not.toContain("body")
    first.unmount()
    const again = drawn("mozaic:forgetting", heading("Your extensions", null), "panel-one")
    expect(toggle(again.host).getAttribute("aria-expanded")).toBe("false")
    again.unmount()
    const other = drawn("mozaic:forgetting", heading("Your extensions", null), "panel-two")
    expect(toggle(other.host).getAttribute("aria-expanded")).toBe("true")
    expect(other.host.textContent).toContain("body")
  })

  it("keeps each title apart", () => {
    const first = drawn("mozaic:titles", heading("Panels", true))
    act(() => toggle(first.host).click())
    first.unmount()
    const other = drawn("mozaic:titles", heading("Rail apps", true))
    expect(toggle(other.host).getAttribute("aria-expanded")).toBe("true")
  })

  it("folds same-titled sections of one panel apart, by which one of that title it is", () => {
    const first = drawn("mozaic:same", heading("Edit", null), "panel", 0)
    const second = drawn("mozaic:same", heading("Edit", null), "panel", 1)
    act(() => toggle(first.host).click())
    expect(toggle(first.host).getAttribute("aria-expanded")).toBe("false")
    expect(toggle(second.host).getAttribute("aria-expanded")).toBe("true")
    first.unmount()
    second.unmount()
    const again = drawn("mozaic:same", heading("Edit", null), "panel", 1)
    expect(toggle(again.host).getAttribute("aria-expanded")).toBe("true")
    const lone = drawn("mozaic:same", heading("Edit", null), "panel", 0)
    expect(toggle(lone.host).getAttribute("aria-expanded")).toBe("false")
  })
})

describe("which section of its title a section is", () => {
  const section = (title: string) => ({ _tag: "section", ...heading(title, null) }) as never
  const text = { _tag: "text", value: "x" } as never
  const blocks = [section("Edit"), text, section("Other"), section("Edit"), text, section("Edit")]

  it("counts the sections of the same title before it in the panel, so a lone one is the first", () => {
    expect(sectionOccurrence(blocks, 0)).toBe(0)
    expect(sectionOccurrence(blocks, 2)).toBe(0)
    expect(sectionOccurrence(blocks, 3)).toBe(1)
    expect(sectionOccurrence(blocks, 5)).toBe(2)
  })
})
