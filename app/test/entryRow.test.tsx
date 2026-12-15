// @vitest-environment jsdom
import { Schema } from "effect"
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, describe, expect, it, vi } from "vitest"
import { ListEntry } from "../src/generated/mozaic_ui.ts"
import type { Connection } from "../src/renderer/connection.ts"
import { EntryRow } from "../src/renderer/ListingView.tsx"

afterEach(() => {
  document.body.innerHTML = ""
})

const entry = (more: object) =>
  Schema.decodeUnknownSync(ListEntry)({
    row: { label: "Start servers", detail: "Start two or more servers" },
    actions: [{ label: "Show me", request: "ask", payload: "{}" }],
    current: false,
    menu: [],
    controls: [],
    badges: [],
    tags: [],
    ...more,
  })

const drawn = (value: ListEntry, onAct = vi.fn()) => {
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
  const host = document.createElement("div")
  document.body.append(host)
  const connection: Connection = Object.create(null)
  act(() =>
    createRoot(host).render(
      <EntryRow connection={connection} stream="s" pkg="p" entry={value} onAct={onAct} onProblem={() => undefined} />,
    ),
  )
  return host
}

describe("a line with a limited description", () => {
  it("puts its action under the description as a link, not at the right", () => {
    const host = drawn(entry({ detailLines: 2 }))
    const link = host.querySelector(".listing-title .clamped-foot .clamped-link")
    expect(link?.textContent).toBe("Show me")
    expect(link?.getAttribute("aria-label")).toBe("Show me: Start servers")
    expect(host.querySelector(".listing-actions button")).toBeNull()
  })

  it("sends the action when the link is pressed", () => {
    const onAct = vi.fn()
    const host = drawn(entry({ detailLines: 2 }), onAct)
    act(() => host.querySelector<HTMLButtonElement>(".clamped-link")?.click())
    expect(onAct).toHaveBeenCalledWith(expect.objectContaining({ label: "Show me" }))
  })

  it("keeps the buttons at the right when no limit is set", () => {
    const host = drawn(entry({}))
    expect(host.querySelector(".listing-actions button")?.textContent).toBe("Show me")
    expect(host.querySelector(".clamped-link")).toBeNull()
  })
})
