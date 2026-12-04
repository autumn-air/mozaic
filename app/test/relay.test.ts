import { EventEmitter, once } from "node:events"
import { mkdtempSync } from "node:fs"
import http from "node:http"
import os from "node:os"
import path from "node:path"
import type { MessagePortMain } from "electron"
import { afterEach, describe, expect, it, vi } from "vitest"
import { type WebSocket, WebSocketServer } from "ws"
import { relay } from "../src/main/relay.ts"

class Port extends EventEmitter {
  posted: unknown[] = []
  closed = false
  postMessage(data: unknown) {
    this.posted.push(data)
  }
  close() {
    if (this.closed) return
    this.closed = true
    this.emit("close")
  }
  start() {}
}

const servers: http.Server[] = []

const daemon = async () => {
  const socket = path.join(mkdtempSync(path.join(os.tmpdir(), "mozaic-relay-")), "mozaicd.sock")
  const server = http.createServer().listen(socket)
  servers.push(server)
  const sockets = new WebSocketServer({ server })
  const received: string[] = []
  const connected = new Promise<WebSocket>((resolve) =>
    sockets.on("connection", (client) => {
      client.on("message", (data) => received.push(data.toString()))
      resolve(client)
    }),
  )
  await once(server, "listening")
  return { socket, connected, received }
}

const relayed = (socket: string) => {
  const port = new Port()
  const lost = vi.fn()
  const hangUp = relay(socket, port as unknown as MessagePortMain, lost)
  return { port, lost, hangUp }
}

afterEach(() => {
  for (const server of servers.splice(0)) server.close()
})

describe("the relay", () => {
  it("carries messages both ways, holding the window's until the daemon answers", async () => {
    const { socket, connected, received } = await daemon()
    const { port } = relayed(socket)
    port.emit("message", { data: '{"_tag":"health"}' })
    const client = await connected
    await vi.waitFor(() => expect(received).toEqual(['{"_tag":"health"}']))
    client.send('{"_tag":"error","id":null,"reason":"x"}')
    client.send(Buffer.from([1, 0, 0, 0, 2]))
    await vi.waitFor(() => expect(port.posted).toHaveLength(2))
    expect(port.posted).toEqual(['{"_tag":"error","id":null,"reason":"x"}', new Uint8Array([1, 0, 0, 0, 2])])
  })

  it("closes the window's port and says so when the daemon goes away", async () => {
    const { socket, connected } = await daemon()
    const { port, lost } = relayed(socket)
    ;(await connected).close()
    await vi.waitFor(() => expect(port.closed).toBe(true))
    expect(lost).toHaveBeenCalledOnce()
  })

  it("says so when no daemon answers at all", async () => {
    const { lost } = relayed(path.join(mkdtempSync(path.join(os.tmpdir(), "mozaic-relay-")), "missing.sock"))
    await vi.waitFor(() => expect(lost).toHaveBeenCalledOnce())
  })

  it("hangs up on the daemon without calling it lost when the window goes", async () => {
    const { socket, connected } = await daemon()
    const { port, lost } = relayed(socket)
    const client = await connected
    port.emit("close")
    await once(client, "close")
    expect(lost).not.toHaveBeenCalled()
  })

  it("hangs up without calling it lost when the page reloads", async () => {
    const { socket, connected } = await daemon()
    const { lost, hangUp } = relayed(socket)
    const client = await connected
    hangUp()
    await once(client, "close")
    await new Promise((resolve) => setTimeout(resolve, 20))
    expect(lost).not.toHaveBeenCalled()
  })
})
