import { Effect, Fiber, Stream } from "effect"
import { afterEach, describe, expect, it, vi } from "vitest"
import { Connection } from "../src/renderer/connection.ts"

const channels: MessageChannel[] = []

const connect = () => {
  const channel = new MessageChannel()
  channels.push(channel)
  const sent: unknown[] = []
  const daemon = channel.port2
  const received = new Promise<void>((resolve) => {
    daemon.onmessage = ({ data }) => {
      sent.push(JSON.parse(data))
      resolve()
    }
  })
  return { connection: new Connection(channel.port1), daemon, sent, received }
}

afterEach(() => {
  for (const channel of channels.splice(0)) {
    channel.port1.close()
    channel.port2.close()
  }
})

describe("the connection", () => {
  it("asks a request and takes only the reply with its id", async () => {
    const { connection, daemon, sent, received } = connect()
    const asked = Effect.runPromise(connection.ask("terminal:a", "mozaic:terminal/run", '{"command":"ls"}'))
    await received
    expect(sent).toEqual([
      { _tag: "request", id: 1, strm: "terminal:a", typ: "mozaic:terminal/run", payload: '{"command":"ls"}' },
    ])
    daemon.postMessage(JSON.stringify({ _tag: "replied", id: 9, reply: "someone else's" }))
    daemon.postMessage(JSON.stringify({ _tag: "replied", id: 1, reply: '{"_tag":"ok","value":null}' }))
    expect(await asked).toBe('{"_tag":"ok","value":null}')
  })

  it("fails a request only on an error with its id", async () => {
    const { connection, daemon, received } = connect()
    const asked = Effect.runPromise(Effect.flip(connection.ask("terminal:a", "mozaic:terminal/run", "{}")))
    await received
    daemon.postMessage(JSON.stringify({ _tag: "error", id: null, reason: "settings.toml won't parse" }))
    daemon.postMessage(JSON.stringify({ _tag: "error", id: 7, reason: "someone else's" }))
    daemon.postMessage(JSON.stringify({ _tag: "error", id: 1, reason: "a request needs its fields" }))
    expect((await asked).message).toBe("a request needs its fields")
  })

  it("routes frames by attach id until detached", async () => {
    const { connection, daemon, sent } = connect()
    const frames: string[] = []
    let arrived = () => {}
    const next = () => new Promise<void>((resolve) => (arrived = resolve))
    const attach = (name: string) =>
      connection.attach(`terminal:${name}`, (frame) => {
        frames.push(`${name} ${frame.join(",")}`)
        arrived()
      })
    const detachA = attach("a")
    let waiting = next()
    daemon.postMessage(new Uint8Array([2, 0, 0, 0, 9]))
    daemon.postMessage(new Uint8Array([1, 0, 0, 0, 5, 6]))
    await waiting
    detachA()
    attach("b")
    waiting = next()
    daemon.postMessage(new Uint8Array([1, 0, 0, 0, 7]))
    daemon.postMessage(new Uint8Array([2, 0, 0, 0, 8]))
    await waiting
    expect(frames).toEqual(["a 5,6", "b 8"])
    await vi.waitFor(() => expect(sent).toHaveLength(3))
    expect(sent).toEqual([
      { _tag: "attach", id: 1, strm: "terminal:a" },
      { _tag: "detach", value: 1 },
      { _tag: "attach", id: 2, strm: "terminal:b" },
    ])
  })

  it("reads stored content by hash", async () => {
    const { connection, daemon, sent, received } = connect()
    const read = Effect.runPromise(connection.read("abc"))
    await received
    expect(sent).toEqual([{ _tag: "readContent", id: 1, hash: "abc" }])
    daemon.postMessage(JSON.stringify({ _tag: "content", id: 1, text: null }))
    expect(await read).toBeNull()
  })

  it("streams a watch's answers and unwatches when the stream stops", async () => {
    const { connection, daemon, sent, received } = connect()
    const fiber = Effect.runFork(
      connection
        .watch("terminal:a", "mozaic:terminal/last-blocks", '{"count":3}')
        .pipe(Stream.take(2), Stream.runCollect),
    )
    await received
    daemon.postMessage(JSON.stringify({ _tag: "answer", id: 1, answer: "[]" }))
    daemon.postMessage(JSON.stringify({ _tag: "answer", id: 7, answer: "elsewhere" }))
    daemon.postMessage(JSON.stringify({ _tag: "unanswered", id: 1, reason: "trapped", stopped: false }))
    const answers = await Effect.runPromise(Fiber.join(fiber))
    expect([...answers].map((watched) => watched._tag)).toEqual(["answer", "unanswered"])
    await vi.waitFor(() => expect(sent).toHaveLength(2))
    expect(sent).toEqual([
      { _tag: "watch", id: 1, strm: "terminal:a", query: "mozaic:terminal/last-blocks", args: '{"count":3}' },
      { _tag: "unwatch", value: 1 },
    ])
  })
})
