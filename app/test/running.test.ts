// @vitest-environment jsdom
import { AsyncResult, AtomRegistry } from "effect/reactivity"
import { afterEach, describe, expect, it, vi } from "vitest"
import { connectionAtom, panelRunningAtom, panelTablesAtom, streamSourceTablesAtom } from "../src/renderer/atoms.ts"
import { Connection } from "../src/renderer/connection.ts"

const TERMINAL = "terminal:a"

const channels: MessageChannel[] = []

afterEach(() => {
  for (const channel of channels.splice(0)) {
    channel.port1.close()
    channel.port2.close()
  }
})

const daemon = () => {
  const channel = new MessageChannel()
  channels.push(channel)
  const busy = new Map<string, boolean>()
  const watching = new Map<number, string>()
  const answer = (id: number, key: string) =>
    channel.port2.postMessage(JSON.stringify({ _tag: "answer", id, answer: String(busy.get(key) ?? false) }))
  channel.port2.onmessage = ({ data }) => {
    const message = JSON.parse(data)
    if (message._tag !== "watch") return
    const key = `${message.strm} ${message.query}`
    watching.set(message.id, key)
    answer(message.id, key)
  }
  const set = (stream: string, query: string, value: boolean) => {
    const key = `${stream} ${query}`
    busy.set(key, value)
    for (const [id, watched] of watching) if (watched === key) answer(id, key)
  }
  return { connection: new Connection(channel.port1), set }
}

const registryWith = (connection: Connection) => {
  const registry = AtomRegistry.make({
    initialValues: [[connectionAtom, AsyncResult.success(connection)]],
  })
  registry.set(panelTablesAtom, [
    { pkg: "mozaic:terminal", table: JSON.stringify({ title: "Terminal", query: "view", busy: "busy" }) },
    { pkg: "mozaic:web", table: JSON.stringify({ title: "Web", query: "page" }) },
  ])
  registry.set(streamSourceTablesAtom, [
    { pkg: "mozaic:terminal", table: JSON.stringify({ query: "items", one: "command", many: "commands" }) },
    {
      pkg: "mozaic:agent",
      table: JSON.stringify({ query: "items", one: "Claude turn", many: "Claude turns", busy: "busy" }),
    },
  ])
  return registry
}

const running = (registry: AtomRegistry.AtomRegistry, kind: string, panel: string) => {
  const atom = panelRunningAtom(kind, panel)
  registry.mount(atom)
  return () => registry.get(atom)
}

describe("a panel running something", () => {
  it("is a terminal running a command, or one whose Claude turn is running", async () => {
    const { connection, set } = daemon()
    const terminal = running(registryWith(connection), "mozaic:terminal", TERMINAL)
    await vi.waitFor(() => expect(terminal()).toBe(false))
    set(TERMINAL, "mozaic:agent/busy", true)
    await vi.waitFor(() => expect(terminal()).toBe(true))
    set(TERMINAL, "mozaic:agent/busy", false)
    await vi.waitFor(() => expect(terminal()).toBe(false))
    set(TERMINAL, "mozaic:terminal/busy", true)
    await vi.waitFor(() => expect(terminal()).toBe(true))
  })

  it("is asked of every stream source with a busy query, even on a panel kind with none of its own", async () => {
    const { connection, set } = daemon()
    const web = running(registryWith(connection), "mozaic:web", "web:a")
    await vi.waitFor(() => expect(web()).toBe(false))
    set("web:a", "mozaic:agent/busy", true)
    await vi.waitFor(() => expect(web()).toBe(true))
  })
})
