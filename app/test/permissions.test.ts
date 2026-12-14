import { describe, expect, it } from "vitest"
import { permissionAllowed } from "../src/main/permissions.ts"

describe("permissionAllowed", () => {
  it("allows fullscreen and copying", () => {
    expect(permissionAllowed("fullscreen")).toBe(true)
    expect(permissionAllowed("clipboard-sanitized-write")).toBe(true)
  })

  it("refuses everything else", () => {
    for (const name of [
      "media",
      "geolocation",
      "notifications",
      "midi",
      "clipboard-read",
      "openExternal",
      "",
      "unknown",
    ]) {
      expect(permissionAllowed(name)).toBe(false)
    }
  })
})
