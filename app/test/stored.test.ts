// @vitest-environment jsdom
import { RegistryContext } from "@effect/atom-react"
import { AsyncResult, AtomRegistry } from "effect/reactivity"
import { act, createElement } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it, vi } from "vitest"
import { connectionAtom } from "../src/renderer/atoms.ts"
import { Connection } from "../src/renderer/connection.ts"
import { StoredBlocks } from "../src/renderer/StoredBlocks.tsx"
import { CLEARED, storedDrawing } from "../src/renderer/stored.ts"

const DRAWING = JSON.stringify([
  { _tag: "heading", value: "Health" },
  { _tag: "markdown", value: "Every server **answers**." },
])

const channels: MessageChannel[] = []
const roots: Root[] = []

afterEach(() => {
  for (const root of roots.splice(0)) act(() => root.unmount())
  for (const channel of channels.splice(0)) {
    channel.port1.close()
    channel.port2.close()
  }
})

const daemon = (kept: Record<string, string>) => {
  const channel = new MessageChannel()
  channels.push(channel)
  channel.port2.onmessage = ({ data }) => {
    const message = JSON.parse(data)
    if (message._tag !== "readContent") return
    const text = kept[message.hash] ?? null
    channel.port2.postMessage(JSON.stringify({ _tag: "content", id: message.id, text }))
  }
  return new Connection(channel.port1)
}

const drawn = (connection: Connection, content: string) => {
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
  const registry = AtomRegistry.make({ initialValues: [[connectionAtom, AsyncResult.success(connection)]] })
  const host = document.createElement("div")
  const root = createRoot(host)
  roots.push(root)
  const stored = createElement(StoredBlocks, {
    connection,
    stream: "panel:sketch",
    pkg: "mozaic:sketch",
    stored: { content },
  })
  act(() => root.render(createElement(RegistryContext.Provider, { value: registry }, stored)))
  return host
}

describe("stored blocks", () => {
  it("decode from the content store's JSON", () => {
    const drawing = storedDrawing(DRAWING)
    expect("blocks" in drawing && drawing.blocks.map((block) => block._tag)).toEqual(["heading", "markdown"])
    expect(storedDrawing(null)).toEqual({ problem: CLEARED })
    const wrong = storedDrawing('[{"_tag":"sparkline"}]')
    expect("problem" in wrong && wrong.problem).toMatch(/^It isn't blocks Mozaic can draw: /)
  })

  it("draw the blocks kept under their hash", async () => {
    const host = drawn(daemon({ abc: DRAWING }), "abc")
    await vi.waitFor(() => expect(host.querySelector("h3")?.textContent).toBe("Health"))
    expect(host.querySelector(".kit-stored")).not.toBeNull()
    expect(host.textContent).toContain("Every server answers.")
  })

  it("say so when their hash is no longer kept", async () => {
    const host = drawn(daemon({}), "gone")
    await vi.waitFor(() => expect(host.textContent).toBe(CLEARED))
  })
})
