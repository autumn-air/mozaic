import { describe, expect, it } from "vitest"
import { answering as answerOf, asked, type Relay, relayed, settled } from "../src/renderer/trustRelay.ts"

const pressed = (fields: Record<string, unknown>) => JSON.stringify({ id: "a1", ...fields })

describe("a button of an agent-made panel that asks first", () => {
  it("is only a relay when it is the panel's own press request", () => {
    expect(relayed("mozaic:file/show", "{}")).toBeNull()
    expect(relayed("mozaic:sketch/press", pressed({}))).toBeNull()
  })

  it("carries the request it stands for, its payload, its stream, and what to say", () => {
    const relay = relayed(
      "mozaic:sketch/press",
      pressed({
        request: "mozaic:terminal/run",
        payload: '{"command":"acme restart"}',
        strm: "panel:t",
        what: "“acme restart”",
        detail: "Your agent drew this panel, so Mozaic asks first.",
      }),
    )
    expect(relay).toEqual({
      id: "a1",
      request: "mozaic:terminal/run",
      payload: '{"command":"acme restart"}',
      strm: "panel:t",
      what: "“acme restart”",
      detail: "Your agent drew this panel, so Mozaic asks first.",
      how: null,
      given: false,
      button: "",
      ticket: "",
    })
  })

  it("puts the text typed into a button that asks where its request wants it", () => {
    const relay = relayed(
      "mozaic:sketch/press",
      pressed({ request: "mozaic:terminal/run", payload: '{"cwd":"/a"}', field: "command", _typed: "ls" }),
    )
    expect(JSON.parse(relay?.payload ?? "{}")).toEqual({ cwd: "/a", command: "ls" })
    expect(relay?.strm).toBeNull()
    expect(relay?.what).toBe("mozaic:terminal/run")
  })

  it("knows which answer of the card was pressed, and ignores any other", () => {
    const how = (value: string) => relayed("mozaic:sketch/press", pressed({ request: "r", how: value }))?.how
    expect(how("once")).toBe("once")
    expect(how("always")).toBe("always")
    expect(how("cancel")).toBe("cancel")
    expect(how("whatever")).toBeNull()
  })

  it("tells the sketch which button was pressed, and names a question by its ticket", () => {
    const relay = relayed(
      "mozaic:sketch/press",
      pressed({ request: "mozaic:git/x", payload: "{}", what: "a push", detail: "Why.", button: "b", ticket: "t" }),
    )
    if (relay === null) throw new Error("a relay")
    expect(JSON.parse(asked(relay))).toEqual({
      id: "a1",
      request: "mozaic:git/x",
      payload: "{}",
      strm: null,
      what: "a push",
      detail: "Why.",
      button: "b",
      given: false,
    })
    expect(JSON.parse(answerOf(relay))).toEqual({ ticket: "t", how: null })
  })
})

const press = (more: Record<string, unknown> = {}) =>
  JSON.stringify({
    id: "0123456789abcdef",
    request: "mozaic:git/switch-branch",
    payload: JSON.stringify({ name: "dev" }),
    strm: null,
    what: "mozaic:git/switch-branch",
    detail: "Your agent drew this panel, so Mozaic asks first.",
    ...more,
  })

const relay = (more: Record<string, unknown> = {}): Relay => {
  const found = relayed("mozaic:sketch/press", press(more))
  if (found === null) throw new Error("not a press")
  return found
}

const answering = (reply: unknown) => {
  const sent: [string, unknown][] = []
  const ask = (type: string, body: string) => {
    sent.push([type, JSON.parse(body)])
    return Promise.resolve(reply)
  }
  return { sent, ask }
}

describe("what a press does", () => {
  it("runs when the sketch says auto mode lets it", async () => {
    const { sent, ask } = answering(true)
    expect(await settled(relay(), ask)).toBe(true)
    expect(sent.map(([type]) => type)).toEqual(["mozaic:sketch/pressed"])
  })

  it("waits when the sketch drew its question", async () => {
    const { ask } = answering(false)
    expect(await settled(relay(), ask)).toBe(false)
  })

  it("says the person typed or filled in part of it, and keeps what they gave", async () => {
    const filled = relay({ text: "mine" })
    expect(JSON.parse(filled.payload)).toEqual({ name: "dev", text: "mine" })
    const typed = relay({ field: "name", _typed: "main" })
    expect(JSON.parse(typed.payload)).toEqual({ name: "main" })
    for (const given of [filled, typed]) {
      const { sent, ask } = answering(false)
      expect(await settled(given, ask)).toBe(false)
      expect(sent).toEqual([["mozaic:sketch/pressed", expect.objectContaining({ given: true })]])
    }
  })

  it("answers its question once, and runs only when that answer is taken", async () => {
    const after = async (how: string) => {
      const { sent, ask } = answering(null)
      const runs = await settled(relay({ how, ticket: "t" }), ask)
      return [runs, sent]
    }
    for (const how of ["once", "always", "cancel"])
      expect(await after(how)).toEqual([how !== "cancel", [["mozaic:sketch/answer-press", { ticket: "t", how }]]])
    const taken = () => Promise.reject(new Error("already answered"))
    await expect(settled(relay({ how: "once", ticket: "t" }), taken)).rejects.toThrow("already answered")
  })
})
