import { describe, expect, it } from "vitest"
import {
  FIRST_SETTINGS,
  FIRST_SIZES,
  firstPlaces,
  firstProviders,
  GROUPS,
  READY_PROMPT,
  STEPS,
  stepsIn,
  welcomeDue,
} from "../src/renderer/welcome.ts"

describe("the Welcome guide", () => {
  it("opens once, on a profile that started fresh", () => {
    expect(welcomeDue("2026-11-23", false)).toBe(true)
    expect(welcomeDue("2026-11-23", true)).toBe(false)
    expect(welcomeDue("", false)).toBe(false)
  })

  it("has nine steps with their own titles, six of them with a Show me", () => {
    expect(STEPS).toHaveLength(9)
    expect(new Set(STEPS.map(({ title }) => title)).size).toBe(9)
    expect(STEPS.filter(({ show }) => show !== null)).toHaveLength(6)
    expect(new Set(STEPS.flatMap(({ show }) => (show === null ? [] : [show]))).size).toBe(6)
  })

  it("asks each first setting inside the step that explains it", () => {
    const asked = (title: string) => STEPS.find((step) => step.title === title)?.asks
    expect(asked("Check your setup")).toEqual(["setup", "tuneUps"])
    expect(asked("Add your first project")).toEqual(["folder"])
    expect(asked("Pick your look")).toEqual(["theme"])
    expect(asked("Run a command")).toEqual(["font", "size"])
    expect(asked("Type @ to ask your agent")).toEqual(["agent"])
    expect(asked("Make your own")).toEqual(["build"])
    expect(STEPS.flatMap(({ asks }) => asks ?? [])).toHaveLength(8)
  })

  it("saves each settings question through its extension's own setting", () => {
    expect(FIRST_SETTINGS).toEqual({
      theme: { pkg: "mozaic:canvas", key: "theme" },
      font: { pkg: "mozaic:terminal", key: "font" },
      size: { pkg: "mozaic:terminal", key: "fontSize" },
      agent: { pkg: "mozaic:agent", key: "provider" },
    })
  })

  it("has a ready prompt that asks for an extension", () => {
    expect(READY_PROMPT).toMatch(/^Make me an extension that /)
    expect(READY_PROMPT).toContain("GitHub pull requests")
    expect(READY_PROMPT).not.toContain("Azure DevOps")
  })

  it("groups them as set up, use it, then change it", () => {
    expect(GROUPS).toEqual(["Set it up", "Use it", "Change it"])
    expect(stepsIn("Set it up").map(({ show }) => show)).toEqual([null, null, null])
    expect(stepsIn("Use it").map(({ show }) => show)).toEqual(["terminal", "claude", "palette"])
    expect(stepsIn("Change it").map(({ show }) => show)).toEqual(["extension", "customize", "new"])
  })

  it("says your agent and promises no automatic offer", () => {
    const words = STEPS.map(({ title, how }) => `${title} ${how}`).join(" ")
    expect(words).not.toContain("Claude")
    expect(words).toContain("you can make a PR")
  })

  it("puts the terminal and Welcome side by side from the origin", () => {
    const { terminal, welcome } = firstPlaces()
    expect(terminal).toEqual({ x: 0, y: 0, ...FIRST_SIZES.terminal })
    expect(welcome.w).toBe(FIRST_SIZES.welcome.w)
    expect(welcome.y).toBe(0)
    expect(welcome.x).toBeGreaterThanOrEqual(terminal.w)
  })

  it("lists Automatic and each installed provider before any is checked", () => {
    const installed = [
      { pkg: "mozaic:agent", hears: ["mozaic:terminal/session-started"] },
      { pkg: "mozaic:claude", hears: ["mozaic:agent/provider-wanted", "mozaic:agent/session-failed"] },
      { pkg: "mozaic:git", hears: [] },
    ]
    expect(firstProviders(installed).map(({ value, name }) => [value, name])).toEqual([
      ["", "Automatic"],
      ["claude", "Claude"],
    ])
  })

  it("lists only Automatic when no provider is installed", () => {
    expect(firstProviders([]).map(({ value }) => value)).toEqual([""])
  })
})
