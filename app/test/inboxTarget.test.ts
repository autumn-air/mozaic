import { describe, expect, test } from "vitest"
import type { Signal } from "../src/generated/mozaic_attention.ts"
import type { Action } from "../src/generated/mozaic_ui.ts"
import { panelToGoTo, workspaceToReopenIn } from "../src/renderer/inboxTarget.ts"
import { seenSignal } from "../src/renderer/seenSignals.ts"

const SHOW = "mozaic:sketch/show-unanswered"

const signal = (source: string, key: string, panel: string | null, request: string, payload: string): Signal => ({
  source,
  key,
  severity: "warn",
  title: key,
  detail: null,
  panel,
  workspace: null,
  actions: [{ label: "Open", strm: "x", request, payload, emphasis: null }],
  raisedAt: 1n,
})

const opening = (request: string, payload: string): Action => ({
  label: "Sidebar",
  request,
  payload,
  strm: "x",
  confirm: null,
  emphasis: null,
  icon: null,
  hint: null,
})

const sketchLine = signal("mozaic:sketch", "/a.sketch.json", "terminal:1", SHOW, '{"path":"/a.sketch.json"}')
const sketchOpen = opening(SHOW, '{"path":"/a.sketch.json"}')

const place = (workspace: string, ...panels: string[]) => ({
  workspace,
  panels: panels.map((panel) => ({ panel })),
})

const raisedIn = (workspace: string | null, panel: string | null) => ({
  ...signal("mozaic:sketch", "/a.sketch.json", panel, SHOW, '{"path":"/a.sketch.json"}'),
  workspace,
})

describe("the workspace a closed panel reopens in", () => {
  const there = [place("main", "terminal:9"), place("jis", "terminal:1")] as never

  test("is the workspace of the terminal that made a closed sketch", () => {
    expect(workspaceToReopenIn(sketchOpen, [sketchLine], there, "main")).toBe("jis")
    const held = { kinds: new Map([["terminal:1", "mozaic:terminal"]]), keys: new Map<string, string>() }
    expect(panelToGoTo(sketchOpen, [sketchLine], held)).toBeNull()
  })

  test("is the workspace the signal names when its panel is gone", () => {
    expect(workspaceToReopenIn(sketchOpen, [raisedIn("jis", "terminal:gone")], there, "main")).toBe("jis")
  })

  test("is nowhere when that workspace is gone too, or you are already in it", () => {
    expect(workspaceToReopenIn(sketchOpen, [raisedIn("old", "terminal:gone")], there, "main")).toBeNull()
    expect(workspaceToReopenIn(sketchOpen, [sketchLine], there, "jis")).toBeNull()
  })

  test("is nowhere for a window request or a row without a signal", () => {
    const show = opening("mozaic:window/show-panel", '{"panel":"terminal:1"}')
    expect(workspaceToReopenIn(show, [sketchLine], there, "main")).toBeNull()
    expect(workspaceToReopenIn(null, [sketchLine], there, "main")).toBeNull()
    expect(workspaceToReopenIn(opening("x", "{}"), [], there, "main")).toBeNull()
  })
})

describe("the panel an Inbox row goes to", () => {
  test("is a sketch's own panel, held in another workspace", () => {
    const held = {
      kinds: new Map([
        ["terminal:1", "mozaic:terminal"],
        ["sketch:9", "mozaic:sketch"],
      ]),
      keys: new Map([["sketch:9", "/a.sketch.json"]]),
    }
    expect(panelToGoTo(sketchOpen, [sketchLine], held)).toBe("sketch:9")
  })

  test("is the panel the signal came from when its own action would only act where you are", () => {
    const line = signal("mozaic:other", "k", "terminal:2", "mozaic:other/open", "{}")
    const held = { kinds: new Map([["terminal:2", "mozaic:terminal"]]), keys: new Map<string, string>() }
    expect(panelToGoTo(opening("mozaic:other/open", "{}"), [line], held)).toBe("terminal:2")
  })

  test("is nowhere when the panel isn't open, so the row's own action runs", () => {
    const held = { kinds: new Map([["terminal:3", "mozaic:terminal"]]), keys: new Map<string, string>() }
    expect(panelToGoTo(sketchOpen, [sketchLine], held)).toBeNull()
  })

  test("still goes straight to an open sketch panel in another workspace", () => {
    const held = {
      kinds: new Map([["sketch:9", "mozaic:sketch"]]),
      keys: new Map([["sketch:9", "/a.sketch.json"]]),
    }
    expect(panelToGoTo(sketchOpen, [raisedIn("jis", "terminal:1")], held)).toBe("sketch:9")
  })

  test("is nowhere for a window request, which already shows its panel, or a row without a panel", () => {
    const held = { kinds: new Map([["terminal:1", "mozaic:terminal"]]), keys: new Map<string, string>() }
    expect(panelToGoTo(opening("mozaic:window/show-panel", '{"panel":"terminal:1"}'), [], held)).toBeNull()
    const app = signal("mozaic:tune", "r", null, "mozaic:window/show-app", "{}")
    expect(panelToGoTo(opening("mozaic:window/show-app", "{}"), [app], held)).toBeNull()
    expect(panelToGoTo(null, [sketchLine], held)).toBeNull()
  })

  test("still lets the sketch clear its line once the window has gone there", () => {
    const held = {
      kinds: new Map([["sketch:9", "mozaic:sketch"]]),
      keys: new Map([["sketch:9", "/a.sketch.json"]]),
    }
    const went = panelToGoTo(sketchOpen, [sketchLine], held)
    expect(went).toBe("sketch:9")
    expect(seenSignal(held.kinds.get(went ?? ""), held.keys.get(went ?? ""), [sketchLine])).toEqual({
      source: "mozaic:sketch",
      key: "/a.sketch.json",
    })
  })
})
