import { describe, expect, it } from "vitest"
import { contrastChoice, higherContrast, strengthened } from "../src/renderer/contrast.ts"
import { spoken } from "../src/renderer/settingRows.ts"

describe("when the window draws higher contrast", () => {
  it("follows macOS unless told otherwise", () => {
    expect(higherContrast("followMacos", true)).toBe(true)
    expect(higherContrast("followMacos", false)).toBe(false)
  })

  it("is always on or always off when set", () => {
    expect(higherContrast("on", false)).toBe(true)
    expect(higherContrast("off", true)).toBe(false)
  })

  it("reads a saved choice and falls back to following macOS", () => {
    expect(contrastChoice("on")).toBe("on")
    expect(contrastChoice("off")).toBe("off")
    expect(contrastChoice("sideways")).toBe("followMacos")
    expect(contrastChoice(undefined)).toBe("followMacos")
  })

  it("is spoken as Follow macOS in the setting", () => {
    expect(spoken("follow-macos")).toBe("Follow macOS")
  })
})

describe("the stronger colours", () => {
  const palette = { fg: "#c6d0f5", line: "#4a5066", muted: "#a5adce", faint: "#7a819c" }

  it("pull borders, muted text, and faint text toward the text colour, through tokens", () => {
    const stronger = strengthened(palette)
    expect(Object.keys(stronger).sort()).toEqual(["--faint", "--line", "--muted"])
    for (const value of Object.values(stronger)) expect(value).toContain("#c6d0f5")
    expect(stronger["--line"]).toContain("#4a5066")
  })
})
