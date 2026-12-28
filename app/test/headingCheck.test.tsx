// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { describe, expect, it } from "vitest"
import type { HeadingCheck, SectionHeading, Sent } from "../src/generated/mozaic_ui.ts"
import { SectionView } from "../src/renderer/SectionView.tsx"
import { sectionRole } from "../src/renderer/section.ts"

const sent: Sent = { request: "tick", payload: "{}" }

const check = (checked: boolean, label: string | null = null): HeadingCheck => ({ checked, label, sent })

const heading = (title: string, ticked: HeadingCheck | null, folds: number | null = 1): SectionHeading => ({
  title,
  rename: null,
  count: null,
  folds,
  closed: null,
  sort: null,
  actions: [],
  priority: null,
  remember: null,
  check: ticked,
})

const drawn = (section: SectionHeading, onCheck: (sent: Sent) => unknown) => {
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  const render = (next: SectionHeading) =>
    act(() =>
      root.render(
        <SectionView
          connection={null as never}
          stream="s"
          pkg="mozaic:checking"
          onProblem={() => {}}
          pending={undefined}
          onAct={() => {}}
          onCheck={onCheck}
          section={next}
          role={sectionRole(0)}
          folded={next.folds !== null}
          onChoose={() => {}}
        >
          {[<p key="body">body</p>]}
        </SectionView>,
      ),
    )
  render(section)
  return { host, render, unmount: () => act(() => root.unmount()) }
}

const box = (host: HTMLElement) => host.querySelector('input[type="checkbox"]') as HTMLInputElement

describe("a section heading with a check", () => {
  it("draws a checkbox that says whether it is checked, named by its label or the title", () => {
    const named = drawn(heading("Draft", check(true, "Post this draft")), () => {})
    expect(box(named.host).checked).toBe(true)
    expect(box(named.host).getAttribute("aria-label")).toBe("Post this draft")
    expect(box(named.host).tabIndex).toBe(0)
    expect(box(named.host).type).toBe("checkbox")
    const plain = drawn(heading("Second", check(false)), () => {})
    expect(box(plain.host).checked).toBe(false)
    expect(box(plain.host).getAttribute("aria-label")).toBe("Second")
    named.unmount()
    plain.unmount()
  })

  it("draws no checkbox without one", () => {
    const none = drawn(heading("Draft", null), () => {})
    expect(box(none.host)).toBeNull()
    none.unmount()
  })

  it("sends its request on a click without folding the section", () => {
    const sentOnes: Sent[] = []
    const view = drawn(heading("Draft", check(false)), (one) => sentOnes.push(one))
    act(() => box(view.host).click())
    expect(sentOnes).toEqual([sent])
    expect(view.host.textContent).toContain("body")
    expect(view.host.querySelector("button.kit-section-toggle")?.getAttribute("aria-expanded")).toBe("true")
    view.unmount()
  })

  it("shows the new state at once, then follows the next drawing", () => {
    const view = drawn(heading("Draft", check(false)), () => new Promise(() => {}))
    act(() => box(view.host).click())
    expect(box(view.host).checked).toBe(true)
    view.render(heading("Draft", check(false)))
    expect(box(view.host).checked).toBe(true)
    view.render(heading("Draft", check(true)))
    expect(box(view.host).checked).toBe(true)
    view.render(heading("Draft", check(false)))
    expect(box(view.host).checked).toBe(false)
    view.unmount()
  })

  it("goes back when its request fails", async () => {
    let fail: (worked: boolean) => void = () => {}
    const view = drawn(
      heading("Draft", check(false)),
      () =>
        new Promise<boolean>((resolve) => {
          fail = resolve
        }),
    )
    act(() => box(view.host).click())
    expect(box(view.host).checked).toBe(true)
    await act(async () => fail(false))
    expect(box(view.host).checked).toBe(false)
    view.unmount()
  })
})
