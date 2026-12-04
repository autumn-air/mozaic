// @vitest-environment jsdom
import { RegistryContext } from "@effect/atom-react"
import { AsyncResult, AtomRegistry } from "effect/reactivity"
import { act, createElement } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it } from "vitest"
import type { Block } from "../src/generated/mozaic_ui.ts"
import { connectionAtom } from "../src/renderer/atoms.ts"
import { Connection } from "../src/renderer/connection.ts"
import { KitBlocks } from "../src/renderer/KitBlocks.tsx"

type Sent = { strm: string; typ: string; payload: unknown }

const channels: MessageChannel[] = []
const roots: Root[] = []

afterEach(() => {
  for (const root of roots.splice(0)) act(() => root.unmount())
  for (const channel of channels.splice(0)) {
    channel.port1.close()
    channel.port2.close()
  }
})

const sent = (request: string, payload: unknown) => ({ request, payload: JSON.stringify(payload) })

const picks: Block = {
  _tag: "picks",
  label: "Ready when",
  picks: {
    many: true,
    options: [
      { value: "redirect", label: "Sign-in redirects", description: null },
      { value: "health", label: "Health is green", description: null },
    ],
  },
  chosen: ["redirect"],
  sent: sent("pick", { key: "ready" }),
}

const tabs: Block = {
  _tag: "tabs",
  label: "View",
  options: [
    { value: "a", label: "Table" },
    { value: "b", label: "Graph" },
  ],
  chosen: "a",
  sent: sent("choose", { key: "view" }),
}

const daemon = (replies: (typ: string) => unknown) => {
  const channel = new MessageChannel()
  channels.push(channel)
  const requests: Sent[] = []
  channel.port2.onmessage = ({ data }) => {
    const message = JSON.parse(data)
    if (message._tag !== "request") return
    requests.push({ strm: message.strm, typ: message.typ, payload: JSON.parse(message.payload) })
    channel.port2.postMessage(
      JSON.stringify({ _tag: "replied", id: message.id, reply: JSON.stringify(replies(message.typ)) }),
    )
  }
  return { connection: new Connection(channel.port1), requests }
}

const drawn = (connection: Connection, blocks: readonly Block[]) => {
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
  const registry = AtomRegistry.make({ initialValues: [[connectionAtom, AsyncResult.success(connection)]] })
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  roots.push(root)
  const kit = createElement(KitBlocks, { connection, stream: "panel:sketch", pkg: "mozaic:sketch", blocks })
  act(() => root.render(createElement(RegistryContext.Provider, { value: registry }, kit)))
  return host
}

const settled = () => act(() => new Promise((done) => setTimeout(done, 20)))

const ok = () => ({ _tag: "ok", value: null })
const failed = () => ({ _tag: "err", value: "the sketch doesn't remember that" })

const box = (host: HTMLElement, label: string) =>
  [...host.querySelectorAll("label")].find((each) => each.textContent?.includes(label))?.querySelector("input")

describe("a sketch's remembered picks", () => {
  it("tick at once and send every option picked, as values, to the sketch's panel", async () => {
    const { connection, requests } = daemon(ok)
    const host = drawn(connection, [picks])
    expect(box(host, "Sign-in redirects")?.checked).toBe(true)
    expect(box(host, "Health is green")?.checked).toBe(false)
    act(() => box(host, "Health is green")?.click())
    expect(box(host, "Health is green")?.checked).toBe(true)
    await settled()
    expect(requests).toEqual([
      { strm: "panel:sketch", typ: "mozaic:sketch/pick", payload: { key: "ready", values: ["redirect", "health"] } },
    ])
    expect(box(host, "Health is green")?.checked).toBe(true)
  })

  it("go back to what the sketch drew when the request fails, and say why", async () => {
    const { connection } = daemon(failed)
    const host = drawn(connection, [picks])
    act(() => box(host, "Health is green")?.click())
    await settled()
    expect(box(host, "Health is green")?.checked).toBe(false)
    expect(host.textContent).toContain("the sketch doesn't remember that")
  })

  it("follow what the sketch draws next", async () => {
    const { connection } = daemon(ok)
    const host = drawn(connection, [picks])
    act(() => box(host, "Health is green")?.click())
    await settled()
    act(() => {
      const root = roots[0]
      const registry = AtomRegistry.make({ initialValues: [[connectionAtom, AsyncResult.success(connection)]] })
      const next = { ...picks, chosen: [] } as Block
      const kit = createElement(KitBlocks, { connection, stream: "panel:sketch", pkg: "mozaic:sketch", blocks: [next] })
      root?.render(createElement(RegistryContext.Provider, { value: registry }, kit))
    })
    expect(box(host, "Sign-in redirects")?.checked).toBe(false)
    expect(box(host, "Health is green")?.checked).toBe(false)
  })
})

describe("a sketch's tabs", () => {
  const tab = (host: HTMLElement, name: string) =>
    [...host.querySelectorAll<HTMLElement>('[role="tab"]')].find((each) => each.textContent === name)

  it("switch at once and send the tab as chosen", async () => {
    const { connection, requests } = daemon(ok)
    const host = drawn(connection, [tabs])
    expect(tab(host, "Table")?.getAttribute("aria-selected")).toBe("true")
    act(() => tab(host, "Graph")?.click())
    expect(tab(host, "Graph")?.getAttribute("aria-selected")).toBe("true")
    expect(tab(host, "Table")?.getAttribute("aria-selected")).toBe("false")
    await settled()
    expect(requests).toEqual([
      { strm: "panel:sketch", typ: "mozaic:sketch/choose", payload: { key: "view", chosen: "b" } },
    ])
  })

  it("stay as they were drawn when the request fails", async () => {
    const { connection } = daemon(failed)
    const host = drawn(connection, [tabs])
    act(() => tab(host, "Graph")?.click())
    await settled()
    expect(tab(host, "Table")?.getAttribute("aria-selected")).toBe("true")
  })

  it("with no request of their own, pass the pick on as they always did", async () => {
    const { connection, requests } = daemon(ok)
    const picked: string[] = []
    Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
    const registry = AtomRegistry.make({ initialValues: [[connectionAtom, AsyncResult.success(connection)]] })
    const host = document.createElement("div")
    document.body.append(host)
    const root = createRoot(host)
    roots.push(root)
    const plain = { ...tabs, sent: null } as Block
    const kit = createElement(KitBlocks, {
      connection,
      stream: "panel:sketch",
      pkg: "mozaic:sketch",
      blocks: [plain],
      onChoose: (value: string) => picked.push(value),
    })
    act(() => root.render(createElement(RegistryContext.Provider, { value: registry }, kit)))
    act(() => tab(host, "Graph")?.click())
    expect(picked).toEqual(["b"])
    expect(tab(host, "Table")?.getAttribute("aria-selected")).toBe("true")
    expect(requests).toEqual([])
  })
})
