import net from "node:net"
import type { MessagePortMain } from "electron"
import WebSocket from "ws"

export const relay = (socket: string, port: MessagePortMain, lost: () => void) => {
  const daemon = new WebSocket("ws://mozaicd/", { createConnection: () => net.connect(socket) })
  const waiting: string[] = []
  let hungUp = false
  const hangUp = () => {
    hungUp = true
    daemon.close()
    port.close()
  }
  daemon.on("open", () => {
    for (const message of waiting.splice(0)) daemon.send(message)
  })
  daemon.on("message", (data: Buffer, binary) => port.postMessage(binary ? new Uint8Array(data) : data.toString()))
  daemon.on("close", () => {
    if (!hungUp) lost()
    port.close()
  })
  daemon.on("error", (error) => console.error(`mozaic: the daemon connection failed: ${error.message}`))
  port.on("message", ({ data }) => {
    if (typeof data !== "string") return
    if (daemon.readyState === WebSocket.OPEN) daemon.send(data)
    else waiting.push(data)
  })
  port.on("close", hangUp)
  port.start()
  return hangUp
}
