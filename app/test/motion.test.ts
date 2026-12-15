import { afterEach, describe, expect, it, vi } from "vitest"
import { stylesheet } from "../scripts/stylesheet.ts"
import { scrollBehavior } from "../src/renderer/motion.ts"

const reduced = (on: boolean) =>
  vi.stubGlobal("matchMedia", (query: string) => ({ matches: on && query.includes("reduce") }))

describe("reduced motion", () => {
  afterEach(() => vi.unstubAllGlobals())

  it("scrolls smoothly unless macOS says to reduce motion", () => {
    reduced(false)
    expect(scrollBehavior()).toBe("smooth")
    reduced(true)
    expect(scrollBehavior()).toBe("auto")
  })

  it("stops every animation, transition, and smooth scroll from one rule in the shared styles", () => {
    const css = stylesheet()
    const rule = css.slice(css.indexOf("@media (prefers-reduced-motion: reduce) {\n  :not("))
    expect(rule).toContain("animation-duration: 0.01ms !important")
    expect(rule).toContain("animation-iteration-count: 1 !important")
    expect(rule).toContain("transition-duration: 0.01ms !important")
    expect(rule).toContain("scroll-behavior: auto !important")
  })
})
