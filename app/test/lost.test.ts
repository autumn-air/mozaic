// @vitest-environment jsdom
import { RegistryContext } from "@effect/atom-react"
import { AtomRegistry } from "effect/reactivity"
import { act, createElement } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it } from "vitest"
import { lostAtom } from "../src/renderer/atoms.ts"
import { Lost } from "../src/renderer/StreamView.tsx"

const roots: Root[] = []

afterEach(() => {
  for (const root of roots.splice(0)) act(() => root.unmount())
  document.body.innerHTML = ""
})

const shown = () => {
  const registry = AtomRegistry.make()
  const unmount = registry.mount(lostAtom)
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  roots.push(root)
  act(() => root.render(createElement(RegistryContext.Provider, { value: registry }, createElement(Lost))))
  const tell = (message: string) =>
    act(() => {
      window.dispatchEvent(new MessageEvent("message", { data: message }))
    })
  return { host, tell, unmount }
}

describe("what the window says about a daemon it lost", () => {
  it("says mozaicd is restarting, with no Reconnect, while it waits for one", () => {
    const { host, tell } = shown()
    tell("daemon-restarting")
    expect(host.textContent).toBe("mozaicd restarting…")
    expect(host.querySelector("button")).toBeNull()
  })

  it("offers Reconnect once the wait gives up", () => {
    const { host, tell } = shown()
    tell("daemon-restarting")
    tell("daemon-lost")
    expect(host.textContent).toBe("mozaicd stopped ·Reconnect")
    expect(host.querySelector("button")?.textContent).toBe("Reconnect")
  })
})
