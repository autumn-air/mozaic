import { Effect } from "effect"
import { afterEach, describe, expect, it, vi } from "vitest"
import { Connection } from "../src/renderer/connection.ts"
import { settingNoted } from "../src/renderer/settingNotes.ts"

const channels: MessageChannel[] = []

const connect = () => {
  const channel = new MessageChannel()
  channels.push(channel)
  const sent: { _tag: string; id: number; strm?: string; typ?: string; payload?: string }[] = []
  channel.port2.onmessage = ({ data }) => sent.push(JSON.parse(data))
  return { connection: new Connection(channel.port1), daemon: channel.port2, sent }
}

afterEach(() => {
  for (const channel of channels.splice(0)) {
    channel.port1.close()
    channel.port2.close()
  }
})

describe("what the window tells Tune-ups about a setting you changed", () => {
  it("is the extension, the key, and a plain value", () => {
    expect(JSON.parse(settingNoted("mozaic:agent", ["quiet-reads"], true, "Quiet reads") ?? "")).toEqual({
      pkg: "mozaic:agent",
      key: ["quiet-reads"],
      value: "true",
      label: "Quiet reads",
    })
    expect(JSON.parse(settingNoted("mozaic:agent", ["quiet-reads"], true) ?? "").label).toBe("")
    expect(JSON.parse(settingNoted("mozaic:canvas", ["theme"], "dark") ?? "").value).toBe('"dark"')
    expect(JSON.parse(settingNoted("mozaic:canvas", ["size"], 14) ?? "").value).toBe("14")
  })

  it("is nothing for a record, a list, a long text, a null, or a setting named like a secret", () => {
    expect(settingNoted("a", ["k"], { on: true })).toBeNull()
    expect(settingNoted("a", ["k"], [1])).toBeNull()
    expect(settingNoted("a", ["k"], null)).toBeNull()
    expect(settingNoted("a", ["k"], "x".repeat(21))).toBeNull()
    expect(settingNoted("a", ["api-token"], "short")).toBeNull()
    expect(settingNoted("a", ["auth", "Password"], "short")).toBeNull()
  })

  it("is sent to Tune-ups once the setting is saved, and not before", async () => {
    const { connection, daemon, sent } = connect()
    const saved = Effect.runPromise(connection.saveSetting("mozaic:agent", ["quiet-reads"], true, "Quiet reads"))
    await vi.waitFor(() => expect(sent).toHaveLength(1))
    expect(sent[0]?._tag).toBe("saveSetting")
    daemon.postMessage(JSON.stringify({ _tag: "saved", value: sent[0]?.id }))
    await saved
    await vi.waitFor(() => expect(sent).toHaveLength(2))
    expect(sent[1]).toMatchObject({ _tag: "request", strm: "mozaic:tune", typ: "mozaic:tune/note-setting" })
    expect(JSON.parse(sent[1]?.payload ?? "")).toEqual({
      pkg: "mozaic:agent",
      key: ["quiet-reads"],
      value: "true",
      label: "Quiet reads",
    })
  })
})
