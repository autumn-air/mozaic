// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it, vi } from "vitest"
import { Guard } from "../src/renderer/Guard.tsx"
import { crashDetails, stoppedTitle } from "../src/renderer/problems.ts"

const roots: Root[] = []

afterEach(() => {
  for (const root of roots.splice(0)) act(() => root.unmount())
  document.body.innerHTML = ""
  vi.restoreAllMocks()
})

const drawn = (element: React.ReactElement) => {
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  roots.push(root)
  act(() => root.render(element))
  return host
}

let broken = true

function Branch() {
  if (broken) throw new TypeError("Cannot read properties of undefined (reading 'branch')")
  return <p>main</p>
}

const buttons = (host: HTMLElement) => [...host.querySelectorAll("button")].map((button) => button.textContent)

describe("a panel or block that throws while drawing", () => {
  it("shows a card in its place and leaves what's beside it", () => {
    broken = true
    vi.spyOn(console, "error").mockImplementation(() => {})
    const host = drawn(
      <div>
        <Guard title="Git's panel stopped">
          <Branch />
        </Guard>
        <p>beside</p>
      </div>,
    )
    expect(host.querySelector('[role="alert"] b')?.textContent).toBe("Git's panel stopped")
    expect(host.querySelector("pre")?.textContent).toContain("TypeError: Cannot read properties of undefined")
    expect(buttons(host)).toEqual(["Try again", "Copy details"])
    expect(host.textContent).toContain("beside")
  })

  it("draws again on Try again", () => {
    broken = true
    vi.spyOn(console, "error").mockImplementation(() => {})
    const host = drawn(
      <Guard title="Git's panel stopped">
        <Branch />
      </Guard>,
    )
    broken = false
    act(() => host.querySelector("button")?.click())
    expect(host.textContent).toBe("main")
  })
})

describe("what a stopped panel says", () => {
  it("names the panel", () => {
    expect(stoppedTitle("Git")).toBe("Git's panel stopped")
    expect(stoppedTitle(undefined)).toBe("This panel stopped")
  })

  it("gives the error and where it was", () => {
    const error = new TypeError("boom")
    expect(crashDetails(error, "\n    at Branch (Branch.tsx:41)")).toBe(
      "TypeError: boom\n    at Branch (Branch.tsx:41)",
    )
    expect(crashDetails("odd", null)).toBe("odd")
  })
})
