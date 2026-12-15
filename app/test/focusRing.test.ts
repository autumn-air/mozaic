import { describe, expect, it } from "vitest"
import { stylesheet } from "../scripts/stylesheet.ts"

const rules = (css: string) =>
  [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map((m) => ({ selector: (m[1] ?? "").trim(), body: m[2] ?? "" }))

const FOCUS_OWNED_ELSEWHERE = [
  ".block-toggle:focus-visible",
  ".board-card-open:focus-visible",
  '.app[tabindex="-1"]:focus',
  ".agent-input textarea",
  ".kit-popover-box:focus",
  ".kit-stepper-field",
]

describe("the keyboard focus ring", () => {
  const all = rules(stylesheet())

  it("is one rule for every focusable control, drawn by the tokens", () => {
    const ring = all.find((rule) => rule.selector === ":focus-visible")
    expect(ring?.body).toContain("outline: var(--focus-ring-width) solid var(--focus-ring)")
    expect(ring?.body).toContain("outline-offset: var(--focus-ring-offset)")
  })

  it("is never switched off except where another element draws it", () => {
    const off = all
      .filter((rule) => /outline: *(none|0);/.test(rule.body))
      .map((rule) => rule.selector)
      .filter((selector) => !FOCUS_OWNED_ELSEWHERE.includes(selector))
    expect(off).toEqual([])
  })

  it("never shows after a click: no rule draws it from :focus alone", () => {
    const loud = all.filter((rule) => /:focus(?![-\w])/.test(rule.selector) && /outline: *\d/.test(rule.body))
    expect(loud.map((rule) => rule.selector)).toEqual([])
  })
})
