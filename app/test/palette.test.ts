import { describe, expect, it } from "vitest"
import { color, fallbackPalette as frappe } from "../src/renderer/palette.ts"

describe("colors", () => {
  it("reads named, indexed, and RGB colors", () => {
    expect(color(frappe, 1)).toBe(frappe.ansi[1])
    expect(color(frappe, 257)).toBe(frappe.background)
    expect(color(frappe, 260)).toBe(frappe.ansi[1])
    expect(color(frappe, (1 << 24) | 9)).toBe(frappe.ansi[9])
    expect(color(frappe, (1 << 24) | 208)).toBe("rgb(255,135,0)")
    expect(color(frappe, (1 << 24) | 244)).toBe("rgb(128,128,128)")
    expect(color(frappe, (2 << 24) | 0x0a141e)).toBe("rgb(10,20,30)")
  })
})
