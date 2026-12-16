// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it, vi } from "vitest"
import { emptyOf } from "../src/renderer/empty.ts"
import { ErrorInboxContext, errorKey } from "../src/renderer/errorInbox.ts"
import { ErrorNotice } from "../src/renderer/kit/ErrorNotice.tsx"
import { Problem } from "../src/renderer/Problem.tsx"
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

describe("an error notice", () => {
  it("says what couldn't be done, keeps the raw message under Details, and offers a way forward", () => {
    const retry = vi.fn()
    const ask = vi.fn()
    const host = drawn(
      <ErrorNotice
        line="Tune-ups couldn't draw this page"
        plain="Tune-ups couldn't draw this page"
        details="out of fuel"
        onRetry={retry}
        onAsk={ask}
      />,
    )
    expect(host.querySelector('[role="alert"] .kit-error-line')?.textContent).toBe("Tune-ups couldn't draw this page")
    expect(host.querySelector("details summary")?.textContent).toBe("Details")
    expect(host.querySelector("details")?.open).toBe(false)
    expect(host.querySelector("pre")?.textContent).toBe("out of fuel")
    expect(buttons(host)).toEqual(["Try again", "Ask your agent to fix it", "Copy", "×"])
    act(() => host.querySelector("button")?.click())
    expect(retry).toHaveBeenCalledOnce()
  })

  it("leaves out Try again and Ask your agent when there's nothing to run them", () => {
    const host = drawn(<ErrorNotice line="It couldn't draw" plain="It couldn't draw" details="why" />)
    expect(buttons(host)).toEqual(["Copy", "×"])
  })

  it("has no Details when the line already says it all", () => {
    const host = drawn(<ErrorNotice line="No such thread" plain="No such thread" details={null} />)
    expect(host.querySelector("details")).toBeNull()
  })

  it("copies the plain line, where it happened, and the raw message", async () => {
    const writeText = vi.fn(() => Promise.resolve())
    vi.stubGlobal("navigator", { clipboard: { writeText } })
    const host = drawn(
      <ErrorNotice line="It couldn't draw" plain="It couldn't draw" details="why" where="the Inbox panel" />,
    )
    await act(async () => host.querySelector<HTMLButtonElement>(".kit-error-actions button")?.click())
    expect(writeText).toHaveBeenCalledWith("It couldn't draw\nWhere: the Inbox panel\n\nwhy")
    expect(buttons(host)).toEqual(["Copied", "×"])
    vi.unstubAllGlobals()
  })

  it("stays until it is closed, and then says so", () => {
    const close = vi.fn()
    const host = drawn(<ErrorNotice line="Oops" plain="Oops" details="raw" onClose={close} />)
    act(() => host.querySelector<HTMLButtonElement>(".kit-error-close")?.click())
    expect(close).toHaveBeenCalledOnce()
    expect(host.querySelector(".kit-error")).toBeNull()
  })

  it("draws as one line with More when compact", () => {
    const host = drawn(<ErrorNotice compact line="Oops" plain="Oops" details="raw" />)
    expect(host.querySelector(".kit-error.compact summary")?.textContent).toBe("OopsMore")
  })

  it("shows Try again on the compact line and keeps Ask and Copy behind More", () => {
    const retry = vi.fn()
    const host = drawn(<ErrorNotice compact line="Oops" plain="Oops" details={null} onRetry={retry} onAsk={() => {}} />)
    const inline = host.querySelector<HTMLButtonElement>(".kit-error-body > button")
    expect(inline?.textContent).toBe("Try again")
    act(() => inline?.click())
    expect(retry).toHaveBeenCalledOnce()
    expect(host.querySelector("details")?.textContent).toContain("Ask your agent to fix it")
    expect(host.querySelector("details")?.textContent).not.toContain("Try again")
  })

  it("keeps an Inbox line while it shows and drops it when it goes", () => {
    const keep = vi.fn()
    const drop = vi.fn()
    const host = document.createElement("div")
    document.body.append(host)
    const root = createRoot(host)
    roots.push(root)
    act(() =>
      root.render(
        <ErrorInboxContext.Provider value={{ keep, drop }}>
          <ErrorNotice line="Oops" plain="Oops" details="raw" />
        </ErrorInboxContext.Provider>,
      ),
    )
    const key = errorKey("Oops", "raw")
    expect(keep).toHaveBeenCalledWith(key, "Oops", "raw", undefined)
    expect(drop).not.toHaveBeenCalled()
    act(() => host.querySelector<HTMLButtonElement>(".kit-error-close")?.click())
    expect(drop).toHaveBeenCalledWith(key)
  })

  it("drops the Inbox line when the action works and the notice goes away", () => {
    const keep = vi.fn()
    const drop = vi.fn()
    const host = document.createElement("div")
    document.body.append(host)
    const root = createRoot(host)
    roots.push(root)
    const shown = (showing: boolean) => (
      <ErrorInboxContext.Provider value={{ keep, drop }}>
        {showing && <ErrorNotice line="Oops" plain="Oops" details="raw" />}
      </ErrorInboxContext.Provider>
    )
    act(() => root.render(shown(true)))
    act(() => root.render(shown(false)))
    expect(drop).toHaveBeenCalledWith(errorKey("Oops", "raw"))
  })
})

describe("a problem", () => {
  it("shows a plain first line over the raw message, named for the action", () => {
    const host = drawn(<Problem text={'weird: {"code": 7}'} label="Make PR" />)
    expect(host.querySelector(".kit-error-line")?.textContent).toBe("Make PR didn't work")
    expect(host.querySelector("pre")?.textContent).toBe('weird: {"code": 7}')
  })

  it("offers Try again where the action can be run again", () => {
    const retry = vi.fn()
    const host = drawn(<Problem text="boom: 1" onRetry={retry} />)
    act(() => host.querySelector<HTMLButtonElement>(".kit-error-actions button")?.click())
    expect(retry).toHaveBeenCalledOnce()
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
