// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { describe, expect, it } from "vitest"
import { ClampedDetail, clampStyle } from "../src/renderer/ClampedDetail.tsx"

const drawn = (lines: number | null) => {
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
  const host = document.createElement("div")
  document.body.append(host)
  act(() => createRoot(host).render(<ClampedDetail text="A long sentence about it" lines={lines} />))
  return host
}

describe("a row's detail limited to some lines", () => {
  it("sets the line count and marks the detail as cut", () => {
    const hint = drawn(2).querySelector(".hint")
    expect(hint?.getAttribute("data-clamped")).toBe("")
    expect(hint instanceof HTMLElement && hint.style.getPropertyValue("--detail-lines")).toBe("2")
  })

  it("draws today's detail when no count is set", () => {
    const host = drawn(null)
    expect(host.querySelector("[data-clamped]")).toBeNull()
    expect(host.querySelector(".clamped-more")).toBeNull()
  })

  it("shows no More button when the text fits", () => {
    expect(drawn(2).querySelector(".clamped-more")).toBeNull()
  })

  it("drops the limit once the rest is shown", () => {
    expect(clampStyle(2, false)).toEqual({ "--detail-lines": 2 })
    expect(clampStyle(2, true)).toBeUndefined()
    expect(clampStyle(null, false)).toBeUndefined()
  })
})

describe("a detail with something after More", () => {
  it("draws it in the same foot line", () => {
    Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
    const host = document.createElement("div")
    document.body.append(host)
    act(() =>
      createRoot(host).render(
        <ClampedDetail text="A long sentence" lines={2} after={<button type="button">Go</button>} />,
      ),
    )
    expect(host.querySelector(".clamped-foot button")?.textContent).toBe("Go")
  })
})
