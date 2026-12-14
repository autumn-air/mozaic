// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it, vi } from "vitest"
import { SetupList } from "../src/renderer/SetupCheck.tsx"
import { fixLabel, setupRows, stillNeeded } from "../src/renderer/setupCheck.ts"

const checks = [
  { name: "node 22.1.0", problem: null, fix: null, optional: false },
  {
    name: "Claude Code",
    problem: "isn't installed",
    fix: { run: "curl -fsSL https://claude.ai/install.sh | bash" },
    optional: false,
  },
  { name: "gh signed in", problem: "isn't signed in", fix: { run: "gh auth login" }, optional: true },
  { name: "npm", problem: "isn't installed", fix: { visit: "https://nodejs.org" }, optional: false },
]

describe("the setup list's rows", () => {
  it("ticks what's there, marks what's missing, and keeps gh optional", () => {
    expect(setupRows(checks).map(({ tone, label, detail, fixLabel }) => [tone, label, detail, fixLabel])).toEqual([
      ["ok", "node 22.1.0", null, null],
      ["bad", "Claude Code isn't installed", null, "Install…"],
      ["warn", "gh signed in isn't signed in", "Only needed for Make a PR", "Sign in…"],
      ["bad", "npm isn't installed", null, "Get it…"],
    ])
  })

  it("names a fix by what it does", () => {
    expect(fixLabel({ run: "claude update" })).toBe("Update…")
    expect(fixLabel({ run: "claude auth login" })).toBe("Sign in…")
    expect(fixLabel({ run: "brew install node" })).toBe("Install…")
  })

  it("counts only what blocks your agent", () => {
    expect(stillNeeded(checks).map(({ name }) => name)).toEqual(["Claude Code", "npm"])
  })
})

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

describe("the setup list", () => {
  it("types a fix's command into a new terminal and opens a link for a page", () => {
    const heard: unknown[] = []
    addEventListener("message", (event) => heard.push(event.data))
    const open = vi.spyOn(window, "open").mockImplementation(() => null)
    const host = drawn(<SetupList setup={{ checks }} onLookAgain={() => {}} />)
    const named = (label: string) => [...host.querySelectorAll("button")].find((each) => each.textContent === label)
    act(() => named("Install…")?.click())
    act(() => named("Get it…")?.click())
    return new Promise<void>((done) =>
      setTimeout(() => {
        expect(heard).toContainEqual({ menu: "new-terminal", text: "curl -fsSL https://claude.ai/install.sh | bash" })
        expect(open).toHaveBeenCalledWith("https://nodejs.org")
        done()
      }, 0),
    )
  })

  it("says so when it couldn't look, and looks again on a press", () => {
    const again = vi.fn()
    const host = drawn(<SetupList setup={{ failed: "timed out" }} onLookAgain={again} />)
    expect(host.textContent).toContain("Couldn't check your setup: timed out")
    act(() => host.querySelector("button")?.click())
    expect(again).toHaveBeenCalledOnce()
  })
})
