import { describe, expect, it } from "vitest"
import { comboOptions, movedActive } from "../src/renderer/kit/combo.ts"

const choice = (value: string, description: string | null = null, group: string | null = null) => ({
  value,
  name: value,
  description,
  group,
})

const CHOICES = [
  choice("opus", "the latest Opus", "Aliases"),
  choice("sonnet", "the latest Sonnet", "Aliases"),
  choice("haiku", "the latest Haiku", "Aliases"),
]

describe("a combobox's options", () => {
  it("are every choice while the field still holds the saved value", () => {
    expect(comboOptions(CHOICES, "opus", "opus")).toEqual({ listed: CHOICES, typed: null })
  })

  it("narrow to the choices whose name, value, or detail has what you type, in any case", () => {
    expect(comboOptions(CHOICES, "SON", "opus").listed.map(({ value }) => value)).toEqual(["sonnet"])
    expect(comboOptions(CHOICES, "latest h", "opus").listed.map(({ value }) => value)).toEqual(["haiku"])
  })

  it("offer what you typed as it is when no choice is exactly that", () => {
    expect(comboOptions(CHOICES, " claude-opus-5-5 ", "opus")).toEqual({ listed: [], typed: "claude-opus-5-5" })
    expect(comboOptions(CHOICES, "so", "opus").typed).toBe("so")
    expect(comboOptions(CHOICES, "sonnet", "opus").typed).toBeNull()
    expect(comboOptions(CHOICES, "  ", "opus")).toEqual({ listed: CHOICES, typed: null })
  })
})

describe("a combobox's active option", () => {
  it("moves down and up through the options, wrapping, and starts at the first or last", () => {
    expect(movedActive(null, 3, 1)).toBe(0)
    expect(movedActive(null, 3, -1)).toBe(2)
    expect(movedActive(2, 3, 1)).toBe(0)
    expect(movedActive(0, 3, -1)).toBe(2)
    expect(movedActive(1, 0, 1)).toBeNull()
  })
})
