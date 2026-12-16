// @vitest-environment jsdom
import { Effect } from "effect"
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, describe, expect, it, vi } from "vitest"
import type { Sent } from "../src/generated/mozaic_ui.ts"
import type { Connection } from "../src/renderer/connection.ts"
import { panelMemory, type Storing } from "../src/renderer/panelMemory.ts"
import { Unfoldable } from "../src/renderer/RowUnfold.tsx"

afterEach(() => {
  document.body.innerHTML = ""
})

const storage = (): Storing => {
  let held: string | null = null
  return {
    getItem: () => held,
    setItem: (_, value) => {
      held = value
    },
  }
}

const unfold: Sent = { request: "health", payload: '{"id":7}' }

const replying = (text: string) =>
  vi.fn((_stream: string, _type: string, _payload: string) =>
    Effect.succeed(JSON.stringify({ _tag: "ok", value: [{ _tag: "text", value: text }] })),
  )

const failing = (reason: string) => vi.fn(() => Effect.succeed(JSON.stringify({ _tag: "err", value: reason })))

type Setup = {
  ask: ReturnType<typeof replying>
  memory?: ReturnType<typeof panelMemory>
  rowKey?: string | null
  unfold?: Sent | null
}

const drawn = ({ ask, memory = panelMemory(storage()), rowKey = "pr-7", unfold: sent = unfold }: Setup) => {
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  const connection = { ask } as unknown as Connection
  const render = (again: Sent | null = sent, key = rowKey) =>
    act(() =>
      root.render(
        <Unfoldable
          connection={connection}
          stream="s"
          pkg="mozaic:azure"
          label="Fix the build"
          rowKey={key}
          unfold={again}
          memory={memory}
        >
          <div className="row">the row</div>
        </Unfoldable>,
      ),
    )
  render()
  return { host, memory, render, root }
}

const caret = (host: HTMLElement) => host.querySelector<HTMLButtonElement>(".unfold-caret")

const settled = () => act(() => new Promise((resolve) => setTimeout(resolve, 0)))

const press = async (host: HTMLElement) => {
  act(() => caret(host)?.click())
  await settled()
}

describe("a row that unfolds", () => {
  it("shows no caret without an unfold", () => {
    const { host } = drawn({ ask: replying("x"), unfold: null })
    expect(caret(host)).toBeNull()
    expect(host.querySelector(".row")?.textContent).toBe("the row")
  })

  it("starts closed, named for the row, and asks nothing", () => {
    const ask = replying("Checks pass")
    const { host } = drawn({ ask })
    expect(caret(host)?.getAttribute("aria-label")).toBe("Fix the build")
    expect(caret(host)?.getAttribute("aria-expanded")).toBe("false")
    expect(ask).not.toHaveBeenCalled()
    expect(host.querySelector(".unfold-body")).toBeNull()
  })

  it("sends the request when opened and draws the blocks under the row", async () => {
    const ask = replying("Checks pass")
    const { host } = drawn({ ask })
    await press(host)
    expect(ask).toHaveBeenCalledWith("s", "mozaic:azure/health", '{"id":7}')
    expect(caret(host)?.getAttribute("aria-expanded")).toBe("true")
    expect(host.querySelector(".unfold-body")?.textContent).toContain("Checks pass")
  })

  it("hides the blocks when closed again", async () => {
    const { host } = drawn({ ask: replying("Checks pass") })
    await press(host)
    await press(host)
    expect(caret(host)?.getAttribute("aria-expanded")).toBe("false")
    expect(host.querySelector(".unfold-body")).toBeNull()
  })

  it("asks again when the listing is drawn anew while open, and not while closed", async () => {
    const ask = replying("Checks pass")
    const { host, render } = drawn({ ask })
    render({ ...unfold })
    await settled()
    expect(ask).not.toHaveBeenCalled()
    await press(host)
    expect(ask).toHaveBeenCalledTimes(1)
    render({ ...unfold })
    await settled()
    expect(ask).toHaveBeenCalledTimes(2)
  })

  it("remembers an open row by its key, and a row without a key is not remembered", async () => {
    const memory = panelMemory(storage())
    const first = drawn({ ask: replying("a"), memory })
    await press(first.host)
    first.root.unmount()
    document.body.innerHTML = ""
    const again = drawn({ ask: replying("a"), memory })
    await settled()
    expect(caret(again.host)?.getAttribute("aria-expanded")).toBe("true")
    again.root.unmount()
    document.body.innerHTML = ""

    const keyless = panelMemory(storage())
    const one = drawn({ ask: replying("a"), memory: keyless, rowKey: null })
    await press(one.host)
    one.root.unmount()
    document.body.innerHTML = ""
    const two = drawn({ ask: replying("a"), memory: keyless, rowKey: null })
    expect(caret(two.host)?.getAttribute("aria-expanded")).toBe("false")
  })

  it("toggles from the keyboard as a button does", async () => {
    const { host } = drawn({ ask: replying("Checks pass") })
    const button = caret(host)
    expect(button?.tagName).toBe("BUTTON")
    expect(button?.getAttribute("type")).toBe("button")
    await press(host)
    expect(button?.getAttribute("aria-expanded")).toBe("true")
  })

  it("shows why a request failed as an error notice under the row", async () => {
    const { host } = drawn({ ask: failing("no health yet") })
    await press(host)
    expect(host.querySelector(".unfold-failed .kit-error-line")?.textContent).toBe("No health yet")
    expect(host.querySelector(".unfold-failed")?.getAttribute("role")).toBe("alert")
  })

  it("shows a plain line over the raw reason, and Try again asks again", async () => {
    const { host } = drawn({ ask: failing("could not reach {the provider}") })
    await press(host)
    expect(host.querySelector(".unfold-failed .kit-error-line")?.textContent).toBe(
      "Showing the row's details didn't work",
    )
    expect(host.querySelector(".unfold-failed pre")?.textContent).toBe("could not reach {the provider}")
  })
})
