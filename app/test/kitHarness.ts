import { RegistryContext } from "@effect/atom-react"
import { AtomRegistry } from "effect/reactivity"
import { act, createElement } from "react"
import { createRoot, type Root } from "react-dom/client"
import { vi } from "vitest"
import type { Block } from "../src/generated/mozaic_ui.ts"
import { Connection } from "../src/renderer/connection.ts"
import { KitBlocks } from "../src/renderer/KitBlocks.tsx"

export type Requested = { readonly strm: string; readonly typ: string; readonly payload: unknown }

const channels: MessageChannel[] = []
const roots: Root[] = []

export const stubBrowser = () => {
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  )
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
}

export const closeKits = () => {
  for (const root of roots.splice(0)) act(() => root.unmount())
  for (const channel of channels.splice(0)) {
    channel.port1.close()
    channel.port2.close()
  }
  document.body.innerHTML = ""
}

export const drawnKit = (blocks: readonly Block[], answer: (request: Requested) => unknown = () => null, pkg = "x") => {
  const channel = new MessageChannel()
  channels.push(channel)
  const sent: Requested[] = []
  channel.port2.onmessage = ({ data }) => {
    const message = JSON.parse(data)
    if (message._tag !== "request") return
    const request = { strm: message.strm, typ: message.typ, payload: JSON.parse(message.payload) }
    sent.push(request)
    const reply = JSON.stringify({ _tag: "ok", value: answer(request) })
    channel.port2.postMessage(JSON.stringify({ _tag: "replied", id: message.id, reply }))
  }
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  roots.push(root)
  const connection = new Connection(channel.port1)
  const registry = AtomRegistry.make()
  const draw = (next: readonly Block[]) =>
    act(() => {
      const kit = createElement(KitBlocks, { connection, stream: "app:x", pkg, blocks: next })
      root.render(createElement(RegistryContext.Provider, { value: registry }, kit))
    })
  draw(blocks)
  return { host, sent, draw, registry }
}

export const settled = async () => {
  for (let turn = 0; turn < 5; turn++) await act(() => new Promise((done) => setImmediate(done)))
}

export const click = (element: Element | null | undefined, init: MouseEventInit = {}) =>
  act(() => {
    element?.dispatchEvent(new MouseEvent("click", { bubbles: true, ...init }))
  })

export const press = (element: Element | null | undefined, key: string, init: KeyboardEventInit = {}) =>
  act(() => {
    element?.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, ...init }))
  })

export const buttonNamed = (host: Element, name: string) =>
  [...host.querySelectorAll("button")].find((button) => button.textContent === name)
