// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from "vitest"
import { closeTopOverlay, type Layer, placed, registerOverlay } from "../src/renderer/overlays.ts"

const held: (() => void)[] = []

afterEach(() => {
  for (const release of held.splice(0).reverse()) release()
  document.body.innerHTML = ""
})

const element = () => {
  const box = document.createElement("div")
  document.body.append(box)
  return box
}

const opened = (layer: Layer, options: Partial<Parameters<typeof registerOverlay>[0]> = {}) => {
  const box = options.element ?? element()
  const dismissed = vi.fn()
  const release = registerOverlay({ layer, element: box, opener: null, dismiss: dismissed, ...options })
  held.push(release)
  return { box, dismissed, release }
}

const pressEscape = () => {
  const event = new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true })
  window.dispatchEvent(event)
  return event
}

const pressed = (target: Element) => target.dispatchEvent(new MouseEvent("pointerdown", { bubbles: true }))

describe("where an overlay is placed", () => {
  it("starts at its layer", () => {
    expect(placed("menu", null, [])).toEqual({ layer: "menu", lift: 0 })
  })

  it("puts a later overlay of the same layer above an earlier one", () => {
    expect(placed("menu", null, [{ layer: "menu", lift: 0 }])).toEqual({ layer: "menu", lift: 1 })
  })

  it("puts a confirm above the menu it was opened from", () => {
    const menu = { layer: "menu" as const, lift: 0 }
    expect(placed("alert", menu, [menu])).toEqual({ layer: "alert", lift: 0 })
  })

  it("keeps a menu opened from a dialog above the dialog", () => {
    const dialog = { layer: "modal" as const, lift: 0 }
    expect(placed("menu", dialog, [dialog])).toEqual({ layer: "modal", lift: 1 })
  })

  it("puts the palette above the Inbox popover", () => {
    const inbox = { layer: "popover" as const, lift: 0 }
    expect(placed("modal", null, [inbox])).toEqual({ layer: "modal", lift: 0 })
  })
})

describe("Escape", () => {
  it("closes only the top overlay", () => {
    const inbox = opened("popover")
    const palette = opened("modal")
    pressEscape()
    expect(palette.dismissed).toHaveBeenCalledTimes(1)
    expect(inbox.dismissed).not.toHaveBeenCalled()
  })

  it("closes the next one down on the next press", () => {
    const inbox = opened("popover")
    const palette = opened("modal")
    pressEscape()
    palette.release()
    pressEscape()
    expect(inbox.dismissed).toHaveBeenCalledTimes(1)
  })

  it("asks for the escape handler when one is given", () => {
    const escaped = vi.fn()
    const palette = opened("modal", { escape: escaped })
    pressEscape()
    expect(escaped).toHaveBeenCalledTimes(1)
    expect(palette.dismissed).not.toHaveBeenCalled()
  })

  it("is left alone when nothing is open", () => {
    expect(pressEscape().defaultPrevented).toBe(false)
  })

  it("skips overlays that cannot be dismissed", () => {
    const menu = opened("menu")
    opened("tooltip", { away: "none", dismissable: false })
    pressEscape()
    expect(menu.dismissed).toHaveBeenCalledTimes(1)
  })

  it("leaves Escape to what is behind it when the top overlay does not take it", () => {
    const inbox = opened("popover")
    const sheet = opened("menu", { escapes: false })
    const event = pressEscape()
    expect(event.defaultPrevented).toBe(false)
    expect(sheet.dismissed).not.toHaveBeenCalled()
    expect(inbox.dismissed).not.toHaveBeenCalled()
  })

  it("still closes an overlay that ignores Escape for the native close command", () => {
    const sheet = opened("popover", { escapes: false })
    expect(closeTopOverlay()).toBe(true)
    expect(sheet.dismissed).toHaveBeenCalledTimes(1)
  })

  it("closes the top one for the native close command", () => {
    const menu = opened("menu")
    expect(closeTopOverlay()).toBe(true)
    expect(menu.dismissed).toHaveBeenCalledTimes(1)
    menu.release()
    expect(closeTopOverlay()).toBe(false)
  })
})

describe("clicks outside", () => {
  it("closes every overlay when the click is outside all of them", () => {
    const inbox = opened("popover")
    const menu = opened("menu")
    pressed(document.body)
    expect(inbox.dismissed).toHaveBeenCalledTimes(1)
    expect(menu.dismissed).toHaveBeenCalledTimes(1)
  })

  it("keeps an overlay when the click lands in one opened above it", () => {
    const inbox = opened("popover")
    const menu = opened("menu")
    const item = document.createElement("button")
    menu.box.append(item)
    pressed(item)
    expect(inbox.dismissed).not.toHaveBeenCalled()
    expect(menu.dismissed).not.toHaveBeenCalled()
  })

  it("closes the ones above when the click lands in one below", () => {
    const inbox = opened("popover")
    const menu = opened("menu")
    const row = document.createElement("button")
    inbox.box.append(row)
    pressed(row)
    expect(inbox.dismissed).not.toHaveBeenCalled()
    expect(menu.dismissed).toHaveBeenCalledTimes(1)
  })

  it("keeps an overlay when the click is on an anchor it keeps", () => {
    const anchor = document.createElement("button")
    anchor.className = "opener"
    document.body.append(anchor)
    const inbox = opened("popover", { keeps: ".opener" })
    pressed(anchor)
    expect(inbox.dismissed).not.toHaveBeenCalled()
  })

  it("counts a click on its own scrim as outside", () => {
    const scrim = document.createElement("div")
    scrim.dataset.scrim = ""
    const box = element()
    box.append(scrim)
    const palette = opened("modal", { element: box })
    pressed(scrim)
    expect(palette.dismissed).toHaveBeenCalledTimes(1)
  })

  it("ignores overlays that do not close on a click away", () => {
    const alert = opened("alert", { away: "none" })
    pressed(document.body)
    expect(alert.dismissed).not.toHaveBeenCalled()
  })

  it("closes on a wheel outside only when asked", () => {
    const popover = opened("popover")
    const palette = opened("modal", { away: "press" })
    document.body.dispatchEvent(new WheelEvent("wheel", { bubbles: true }))
    expect(popover.dismissed).toHaveBeenCalledTimes(1)
    expect(palette.dismissed).not.toHaveBeenCalled()
  })
})

describe("focus", () => {
  it("returns to the opener when the overlay closes with nothing focused", async () => {
    const opener = document.createElement("button")
    document.body.append(opener)
    opener.focus()
    const menu = opened("menu", { opener })
    const item = document.createElement("button")
    menu.box.append(item)
    item.focus()
    menu.box.remove()
    menu.release()
    await Promise.resolve()
    expect(document.activeElement).toBe(opener)
  })

  it("leaves focus where it went when something else took it", async () => {
    const opener = document.createElement("button")
    const other = document.createElement("input")
    document.body.append(opener, other)
    const menu = opened("menu", { opener })
    other.focus()
    menu.release()
    await Promise.resolve()
    expect(document.activeElement).toBe(other)
  })
})

describe("what is behind a dialog", () => {
  it("makes the page and the overlays below inert, and gives them back", () => {
    const page = document.createElement("main")
    document.body.append(page)
    const inbox = opened("popover")
    const dialog = opened("modal")
    expect(page.hasAttribute("inert")).toBe(true)
    expect(inbox.box.hasAttribute("inert")).toBe(true)
    expect(dialog.box.hasAttribute("inert")).toBe(false)
    dialog.release()
    expect(page.hasAttribute("inert")).toBe(false)
    expect(inbox.box.hasAttribute("inert")).toBe(false)
  })

  it("leaves the dialog alive under a list that keeps the focus where it opened, such as a combobox's", () => {
    const page = document.createElement("main")
    document.body.append(page)
    const dialog = opened("modal")
    const field = document.createElement("input")
    dialog.box.append(field)
    const list = opened("menu", { opener: field, blocking: false })
    expect(dialog.box.hasAttribute("inert")).toBe(false)
    expect(list.box.hasAttribute("inert")).toBe(false)
    expect(page.hasAttribute("inert")).toBe(true)
    expect(pressEscape().defaultPrevented).toBe(true)
    expect(list.dismissed).toHaveBeenCalledOnce()
    expect(dialog.dismissed).not.toHaveBeenCalled()
  })

  it("keeps the page inert while a second dialog is still open", () => {
    const page = document.createElement("main")
    document.body.append(page)
    const first = opened("modal")
    const second = opened("alert")
    expect(first.box.hasAttribute("inert")).toBe(true)
    second.release()
    expect(page.hasAttribute("inert")).toBe(true)
    expect(first.box.hasAttribute("inert")).toBe(false)
  })
})
