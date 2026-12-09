// @vitest-environment jsdom
import { act, createElement, Fragment, useEffect } from "react"
import { createRoot } from "react-dom/client"
import { describe, expect, it } from "vitest"
import { CLOSE, panelArranged, panelSnapped, useCloses, workspaceNumbered } from "../src/renderer/menu.ts"
import { registerOverlay } from "../src/renderer/overlays.ts"

function Panel({ closed }: { closed: string[] }) {
  useCloses(() => {
    closed.push("panel")
    return true
  })
  return null
}

function Beneath({ closed, name, holds }: { closed: string[]; name: string; holds: boolean }) {
  useCloses(() => {
    if (holds) closed.push(name)
    return holds
  })
  return null
}

function Dialog({ closed }: { closed: string[] }) {
  useEffect(
    () =>
      registerOverlay({
        layer: "modal",
        element: document.createElement("div"),
        opener: null,
        dismiss: () => closed.push("dialog"),
      }),
    [closed],
  )
  return null
}

const close = () => dispatchEvent(new MessageEvent("message", { data: { menu: CLOSE }, source: window }))

describe("⌘W", () => {
  it("closes the dialog or scratch on top first, then what's beneath it", () => {
    Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
    const closed: string[] = []
    const root = createRoot(document.createElement("div"))
    const panel = createElement(Panel, { closed })
    act(() => root.render(panel))
    act(close)
    expect(closed).toEqual(["panel"])
    act(() => root.render(createElement(Fragment, null, panel, createElement(Dialog, { closed }))))
    act(close)
    expect(closed).toEqual(["panel", "dialog"])
    act(() => root.render(panel))
    act(close)
    expect(closed).toEqual(["panel", "dialog", "panel"])
    act(() => root.unmount())
  })

  it("closes one thing a press, the first beneath that has something to close", () => {
    Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
    const closed: string[] = []
    const root = createRoot(document.createElement("div"))
    const beneath = (holds: readonly [boolean, boolean, boolean]) =>
      createElement(
        Fragment,
        null,
        createElement(Beneath, { key: "tab", closed, name: "tab", holds: holds[0] }),
        createElement(Beneath, { key: "panel", closed, name: "panel", holds: holds[1] }),
        createElement(Beneath, { key: "other", closed, name: "other", holds: holds[2] }),
      )
    act(() => root.render(beneath([true, true, true])))
    act(close)
    expect(closed).toEqual(["tab"])
    act(() => root.render(beneath([false, true, true])))
    act(close)
    expect(closed).toEqual(["tab", "panel"])
    act(() => root.render(beneath([false, false, false])))
    act(close)
    expect(closed).toEqual(["tab", "panel"])
    act(() => root.unmount())
  })
})

describe("menu commands", () => {
  it("name a workspace by its place from ⌘1 to ⌘9", () => {
    expect(workspaceNumbered("workspace-1")).toBe(0)
    expect(workspaceNumbered("workspace-9")).toBe(8)
    expect(workspaceNumbered("workspace-0")).toBeNull()
    expect(workspaceNumbered("close")).toBeNull()
  })

  it("move or resize the panel you're in one way", () => {
    expect(panelArranged("move-left")).toEqual({ resize: false, direction: "left" })
    expect(panelArranged("resize-down")).toEqual({ resize: true, direction: "down" })
    expect(panelArranged("move-sideways")).toBeNull()
    expect(panelArranged("next-panel")).toBeNull()
  })

  it("snap the panel you're in to a half of the view", () => {
    expect(panelSnapped("snap-left")).toBe("left")
    expect(panelSnapped("snap-down")).toBe("down")
    expect(panelSnapped("snap-sideways")).toBeNull()
    expect(panelSnapped("move-left")).toBeNull()
  })
})
