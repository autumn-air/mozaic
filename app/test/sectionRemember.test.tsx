// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { describe, expect, it } from "vitest"
import type { SectionHeading } from "../src/generated/mozaic_ui.ts"
import { SectionView } from "../src/renderer/SectionView.tsx"
import { sectionRole } from "../src/renderer/section.ts"

const heading = (title: string, remember: boolean | null): SectionHeading => ({
  title,
  count: null,
  folds: 1,
  closed: null,
  sort: null,
  actions: [],
  priority: null,
  remember,
})

const drawn = (pkg: string, section: SectionHeading) => {
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  act(() =>
    root.render(
      <SectionView
        connection={null as never}
        stream="s"
        pkg={pkg}
        onProblem={() => {}}
        pending={undefined}
        onAct={() => {}}
        section={section}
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
    const second = drawn("mozaic:remembering", heading("Your extensions", true))
    expect(toggle(second.host).getAttribute("aria-expanded")).toBe("false")
    expect(second.host.textContent).not.toContain("body")
  })

  it("starts open again when remember is left out", () => {
    const first = drawn("mozaic:forgetting", heading("Your extensions", null))
    act(() => toggle(first.host).click())
    expect(first.host.textContent).not.toContain("body")
    first.unmount()
    const second = drawn("mozaic:forgetting", heading("Your extensions", null))
    expect(toggle(second.host).getAttribute("aria-expanded")).toBe("true")
    expect(second.host.textContent).toContain("body")
  })

  it("keeps each title apart", () => {
    const first = drawn("mozaic:titles", heading("Panels", true))
    act(() => toggle(first.host).click())
    first.unmount()
    const other = drawn("mozaic:titles", heading("Rail apps", true))
    expect(toggle(other.host).getAttribute("aria-expanded")).toBe("true")
  })
})
