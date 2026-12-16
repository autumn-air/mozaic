// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it } from "vitest"
import type { ToWindow } from "../src/generated/mozaic_window.ts"
import type { Connection } from "../src/renderer/connection.ts"
import { Problems } from "../src/renderer/Problems.tsx"

const roots: Root[] = []

afterEach(() => {
  for (const root of roots.splice(0)) act(() => root.unmount())
  document.body.innerHTML = ""
})

const drawn = () => {
  let heard: (message: ToWindow) => void = () => {}
  const connection = {
    listen: (listener: (message: ToWindow) => void) => {
      heard = listener
      return () => {}
    },
  } as unknown as Connection
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  roots.push(root)
  act(() => root.render(<Problems connection={connection} stream="terminal:a" />))
  return { host, hear: (message: ToWindow) => act(() => heard(message)) }
}

describe("what a terminal's start failure and a stopped extension show", () => {
  it("is the error notice, with a plain line and the raw reason under Details", () => {
    const { host, hear } = drawn()
    hear({
      _tag: "notice",
      pkg: "mozaic:terminal",
      reason: "ran out of fuel",
      failed: true,
      strm: "terminal:a",
    } as ToWindow)
    expect(host.querySelector(".kit-error-line")?.textContent).toBe("The terminal extension stopped")
    expect(host.querySelector(".kit-error-details")?.textContent).toBe("mozaic:terminal stopped: ran out of fuel")
  })

  it("goes when you close it", () => {
    const { host, hear } = drawn()
    hear({ _tag: "error", id: null, reason: "couldn't start the shell: no such file" } as ToWindow)
    expect(host.querySelector(".kit-error")).not.toBeNull()
    act(() => host.querySelector<HTMLButtonElement>(".kit-error-close")?.click())
    expect(host.querySelector(".kit-error")).toBeNull()
  })
})
