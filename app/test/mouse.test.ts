// @vitest-environment jsdom
import { describe, expect, it } from "vitest"
import { buttonOf, clicksForApp, motionForApp, steppedBy, WheelSteps, wheelForApp } from "../src/renderer/mouse.ts"

describe("the mouse", () => {
  it("goes to an app that asked for it, unless Shift is held to select", () => {
    expect(clicksForApp("clicks", false)).toBe(true)
    expect(clicksForApp("clicks", true)).toBe(false)
    expect(clicksForApp("off", false)).toBe(false)
  })

  it("scrolls a full-screen app even when it didn't ask for the mouse", () => {
    expect(wheelForApp("off", true, false)).toBe(true)
    expect(wheelForApp("off", false, false)).toBe(false)
    expect(wheelForApp("drag", false, false)).toBe(true)
    expect(wheelForApp("drag", true, true)).toBe(false)
  })

  it("reports motion only in the modes that want it", () => {
    expect(motionForApp("motion", false)).toBe(true)
    expect(motionForApp("drag", false)).toBe(false)
    expect(motionForApp("drag", true)).toBe(true)
    expect(motionForApp("clicks", true)).toBe(false)
  })

  it("follows the back or forward control in the panel, sidebar, or dialog under its back and forward buttons", () => {
    document.body.innerHTML = `
      <section data-panel="app:pages"><button data-back>‹ All</button><p>a page</p></section>
      <section data-panel="web"><button data-back disabled>Back</button><button data-forward>Forward</button><p>a site</p></section>
      <aside><span>a sidebar</span></aside>
      <p>the canvas</p>`
    const pages = document.querySelector('[data-panel="app:pages"] p')
    const site = document.querySelector('[data-panel="web"] p')
    const sidebar = document.querySelector("aside span")
    const canvas = document.querySelector("body > p")
    expect(steppedBy(pages, 3)?.textContent).toBe("‹ All")
    expect(steppedBy(pages, 4)).toBeNull()
    expect(steppedBy(site, 3)).toBeNull()
    expect(steppedBy(site, 4)?.textContent).toBe("Forward")
    expect(steppedBy(sidebar, 3)).toBeNull()
    expect(steppedBy(canvas, 3)).toBeNull()
    expect(steppedBy(pages, 0)).toBeNull()
  })

  it("maps the main, middle, and secondary buttons", () => {
    expect([0, 1, 2, 3].map(buttonOf)).toEqual(["left", "middle", "right", undefined])
  })

  it("turns trackpad pixels into one wheel step per row, keeping the remainder", () => {
    const steps = new WheelSteps(18)
    expect(steps.take(10, 0)).toEqual([])
    expect(steps.take(10, 0)).toEqual(["wheelDown"])
    expect(steps.take(-40, 0)).toEqual(["wheelUp", "wheelUp"])
    expect(new WheelSteps(18).take(3, 1)).toEqual(["wheelDown", "wheelDown", "wheelDown"])
  })
})
