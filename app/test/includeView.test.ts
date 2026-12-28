// @vitest-environment jsdom
import { act, createElement } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it } from "vitest"
import type { Connection } from "../src/renderer/connection.ts"
import { IncludeView } from "../src/renderer/IncludeBlock.tsx"
import type { IncludeShown } from "../src/renderer/include.ts"

const roots: Root[] = []

afterEach(() => {
  for (const root of roots.splice(0)) act(() => root.unmount())
})

const drawn = (shown: IncludeShown | undefined) => {
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
  const host = document.createElement("div")
  const root = createRoot(host)
  roots.push(root)
  const connection = {} as Connection
  act(() =>
    root.render(
      createElement(IncludeView, {
        connection,
        stream: "terminal:a",
        query: "mozaic:git/current-repo",
        pkg: "mozaic:git",
        shown,
      }),
    ),
  )
  return host
}

describe("an include", () => {
  it("says it is loading, in one quiet line, before anything has come", () => {
    const state = drawn(undefined).querySelector(".kit-include-state")
    expect(state?.textContent).toBe("Loading…")
    expect(state?.getAttribute("role")).toBe("status")
  })

  it("says why it failed in full, marked as failed", () => {
    const state = drawn({ unanswered: "mozaic:git isn't installed.\nTry adding it." }).querySelector(
      ".kit-include-state.failed",
    )
    expect(state?.textContent).toBe("Can't show mozaic:git/current-repo: mozaic:git isn't installed. Try adding it.")
  })

  it("says there is nothing to show instead of drawing nothing", () => {
    expect(drawn({ blocks: [] }).querySelector(".kit-include-state")?.textContent).toBe(
      "mozaic:git/current-repo has nothing to show.",
    )
  })

  it("draws the blocks it was given", () => {
    const host = drawn({
      blocks: [
        {
          _tag: "table",
          columns: ["branch"],
          rows: [["main"]],
          cells: null,
          sortable: null,
          sorted: null,
          selectable: null,
        },
      ],
    })
    expect(host.querySelector(".kit-include-state")).toBeNull()
    expect(host.querySelector(".kit-include")?.textContent).toContain("main")
  })
})
