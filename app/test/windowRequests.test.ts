import { describe, expect, it } from "vitest"
import { clockOf } from "../src/renderer/chapters.ts"
import { closedPanelOf, dismissalOf, offeredOn } from "../src/renderer/closedRow.ts"
import { hintOf } from "../src/renderer/rowHint.ts"
import { isWindowRequest, windowRequestOf } from "../src/renderer/windowRequests.ts"

describe("a request to the window", () => {
  it("is named for the window, so the window answers it and no extension is asked", () => {
    expect(isWindowRequest("mozaic:window/show-panel")).toBe(true)
    expect(isWindowRequest("mozaic:attention/dismiss")).toBe(false)
  })

  it("shows a panel, an app, or a thread", () => {
    expect(windowRequestOf("mozaic:window/show-panel", '{"panel":"terminal:1"}')).toEqual({
      kind: "panel",
      panel: "terminal:1",
    })
    expect(windowRequestOf("mozaic:window/show-app", '{"app":"mozaic:tune/tune-ups"}')).toEqual({
      kind: "app",
      app: "mozaic:tune/tune-ups",
    })
    expect(windowRequestOf("mozaic:window/show-thread", '{"thread":"t1","strm":"thread:mozaic:file|/a.ts"}')).toEqual({
      kind: "thread",
      thread: "t1",
      subject: "mozaic:file|/a.ts",
    })
  })

  it("shows an extension's page in Extensions", () => {
    expect(windowRequestOf("mozaic:window/show-extension", '{"pkg":":script:cards"}')).toEqual({
      kind: "extension",
      pkg: ":script:cards",
    })
    expect(windowRequestOf("mozaic:window/show-extension", "{}")).toBeNull()
  })

  it("says nothing for a payload that doesn't name what to show", () => {
    expect(windowRequestOf("mozaic:window/show-panel", "{}")).toBeNull()
    expect(windowRequestOf("mozaic:window/show-panel", "nope")).toBeNull()
    expect(windowRequestOf("mozaic:window/show-thread", '{"thread":"t1","strm":"elsewhere"}')).toBeNull()
    expect(windowRequestOf("mozaic:window/fly", "{}")).toBeNull()
  })
})

describe("a row's second line", () => {
  it("says where, what, and when, leaving out what it doesn't have", () => {
    const at = new Date(2026, 11, 5, 14, 32).getTime()
    expect(hintOf("Acme", "Claude", BigInt(at))).toBe(`Acme · Claude · ${clockOf(at)}`)
    expect(hintOf(undefined, "Tune-ups", null)).toBe("Tune-ups")
    expect(hintOf(undefined, null, BigInt(at))).toBe(clockOf(at))
    expect(hintOf(undefined, null, null)).toBeNull()
  })
})

describe("a row whose panel has closed", () => {
  const open = {
    label: "make failed",
    strm: "mozaic:window",
    request: "mozaic:window/show-panel",
    payload: '{"panel":"terminal:9"}',
    emphasis: null,
    confirm: null,
    icon: null,
    hint: null,
  }
  const workspaces = [{ panels: [{ panel: "terminal:1" }] }]

  it("is found when its open shows a panel no workspace holds", () => {
    expect(closedPanelOf(open, workspaces)).toBe("terminal:9")
    expect(closedPanelOf({ ...open, payload: '{"panel":"terminal:1"}' }, workspaces)).toBeNull()
  })

  it("is not found before the workspaces are known, or for an open that is not a panel", () => {
    expect(closedPanelOf(open, [])).toBeNull()
    expect(closedPanelOf({ ...open, request: "mozaic:window/show-app", payload: '{"app":"a"}' }, workspaces)).toBeNull()
    expect(closedPanelOf(null, workspaces)).toBeNull()
  })

  it("says closed at the end of its second line", () => {
    expect(hintOf("Main", "Claude", 0n, true)?.endsWith(" · closed")).toBe(true)
    expect(hintOf("Main", "Claude", null, false)).toBe("Main · Claude")
  })

  it("is offered the Dismiss action", () => {
    expect(dismissalOf([open, { ...open, label: "Dismiss" }])?.label).toBe("Dismiss")
    expect(dismissalOf([open])).toBeNull()
  })

  it("stops offering to ask about its command, and keeps every other action", () => {
    const ask = { ...open, label: "Ask your agent", request: "mozaic:agent/ask-about-command" }
    const actions = [ask, { ...open, label: "Run again" }, { ...open, label: "Dismiss" }]
    expect(offeredOn(actions, true).map(({ label }) => label)).toEqual(["Run again", "Dismiss"])
    expect(offeredOn(actions, false)).toEqual(actions)
  })
})
