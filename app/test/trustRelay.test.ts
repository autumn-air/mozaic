import { describe, expect, it } from "vitest"
import { asked, ofId, relayed } from "../src/renderer/trustRelay.ts"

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

  it("keeps what a form or a tick list added to the button", () => {
    const relay = relayed(
      "mozaic:sketch/press",
      pressed({ request: "mozaic:git/x", payload: '{"name":"dev"}', keys: ["a"] }),
    )
    expect(JSON.parse(relay?.payload ?? "{}")).toEqual({ name: "dev", keys: ["a"] })
  })

  it("knows which answer of the card was pressed, and ignores any other", () => {
    const how = (value: string) => relayed("mozaic:sketch/press", pressed({ request: "r", how: value }))?.how
    expect(how("once")).toBe("once")
    expect(how("always")).toBe("always")
    expect(how("cancel")).toBe("cancel")
    expect(how("whatever")).toBeNull()
  })

  it("tells the sketch what to draw its question about, and names a press by its id", () => {
    const relay = relayed(
      "mozaic:sketch/press",
      pressed({ request: "mozaic:git/x", payload: "{}", what: "a push", detail: "Why." }),
    )
    if (relay === null) throw new Error("a relay")
    expect(JSON.parse(asked(relay))).toEqual({
      id: "a1",
      request: "mozaic:git/x",
      payload: "{}",
      strm: null,
      what: "a push",
      detail: "Why.",
    })
    expect(ofId(relay)).toBe('{"id":"a1"}')
  })
})
