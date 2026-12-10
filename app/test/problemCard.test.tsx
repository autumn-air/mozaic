// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it, vi } from "vitest"
import { emptyOf } from "../src/renderer/empty.ts"
import { ProblemCard } from "../src/renderer/kit/ProblemCard.tsx"
import { askToFix, couldntDraw } from "../src/renderer/problems.ts"

const roots: Root[] = []

afterEach(() => {
  for (const root of roots.splice(0)) act(() => root.unmount())
  document.body.innerHTML = ""
})

const drawn = (element: React.ReactElement) => {
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  roots.push(root)
  act(() => root.render(element))
  return host
}

const buttons = (host: HTMLElement) => [...host.querySelectorAll("button")].map((button) => button.textContent)

describe("a problem card", () => {
  it("says what couldn't be done, shows the details, and offers a way forward", () => {
    const retry = vi.fn()
    const ask = vi.fn()
    const host = drawn(
      <ProblemCard title="Tune-ups couldn't draw this page" details="out of fuel" onRetry={retry} onAsk={ask} />,
    )
    expect(host.querySelector('[role="alert"] b')?.textContent).toBe("Tune-ups couldn't draw this page")
    expect(host.querySelector("pre")?.textContent).toBe("out of fuel")
    expect(buttons(host)).toEqual(["Try again", "Ask your agent to fix it", "Copy details"])
    act(() => host.querySelector("button")?.click())
    expect(retry).toHaveBeenCalledOnce()
  })

  it("leaves out Try again and Ask your agent when there's nothing to run them", () => {
    const host = drawn(<ProblemCard title="It couldn't draw" details="why" />)
    expect(buttons(host)).toEqual(["Copy details"])
  })

  it("copies the title and the details", async () => {
    const writeText = vi.fn(() => Promise.resolve())
    vi.stubGlobal("navigator", { clipboard: { writeText } })
    const host = drawn(<ProblemCard title="It couldn't draw" details="why" />)
    await act(async () => host.querySelector("button")?.click())
    expect(writeText).toHaveBeenCalledWith("It couldn't draw\n\nwhy")
    expect(buttons(host)).toEqual(["Copied"])
    vi.unstubAllGlobals()
  })
})

describe("what a problem says", () => {
  it("names what couldn't draw when it knows", () => {
    expect(couldntDraw("Tune-ups")).toBe("Tune-ups couldn't draw this page")
    expect(couldntDraw(undefined)).toBe("This page couldn't be drawn")
  })

  it("asks the agent to find out why, with the details", () => {
    expect(askToFix("Tune-ups couldn't draw this page", "out of fuel")).toBe(
      "Tune-ups couldn't draw this page. Find out why and fix it. What Mozaic said:\n\nout of fuel",
    )
  })
})

describe("a listing's empty words", () => {
  it("draw as the empty block, the first sentence its title and the rest under it", () => {
    expect(emptyOf("No sketches yet. Ask your agent to draw one, or save one in your sketches folder.")).toEqual({
      icon: null,
      title: "No sketches yet",
      detail: "Ask your agent to draw one, or save one in your sketches folder.",
      action: null,
    })
  })

  it("keep one sentence as the title alone, without its period", () => {
    expect(emptyOf("Nothing in the store matches.")).toEqual({
      icon: null,
      title: "Nothing in the store matches",
      detail: null,
      action: null,
    })
    expect(emptyOf("Empty").title).toBe("Empty")
  })
})
