import { describe, expect, it } from "vitest"
import { askSheet, heldWithSheet, noted, ranAs, runSheet } from "../src/renderer/scratch.ts"

describe("scratch", () => {
  it("quote what you type for the command", () => {
    expect(ranAs("mozaic http", `POST :3000/users {"name": "O'Hara"}`)).toBe(
      `mozaic http 'POST :3000/users {"name": "O'\\''Hara"}'`,
    )
  })

  it("dates a note's entry", () => {
    expect(noted("  fix slot 2  ", new Date(2026, 10, 13, 10, 42))).toMatch(/^\n## .+2026.+\n\nfix slot 2\n$/)
  })
})

describe("the panels a window knows the folders of", () => {
  const held = [{ panel: "panel:a", kind: "mozaic:terminal" }]
  const sheet = (panel: string | null) => ({
    stage: "sheet" as const,
    pkg: "mozaic:ask-and-run",
    sheet: { panel: "mozaic:terminal" },
    panel,
  })

  it("include the panel a scratch sheet is showing, so its composer knows where to ask", () => {
    expect(heldWithSheet(held, sheet("terminal:s"))).toEqual([
      ...held,
      { panel: "terminal:s", kind: "mozaic:terminal" },
    ])
  })

  it("stay as they are while the sheet is starting, with no sheet, or with a note", () => {
    expect(heldWithSheet(held, sheet(null))).toBe(held)
    expect(heldWithSheet(held, null)).toBe(held)
    expect(heldWithSheet(held, { stage: "note" })).toBe(held)
  })
})

describe("the sheets ⌘P opens", () => {
  it("ask your agent with a field for a follow-up, and let go of what you dismiss", () => {
    const sheet = askSheet("why?", "/work")
    expect(sheet).toMatchObject({
      title: "Your agent",
      request: "ask",
      keep: "keep-scratch",
      dismiss: "dismiss-scratch",
    })
    expect(JSON.parse(sheet.payload)).toEqual({ text: "why?", cwd: "/work" })
    expect(sheet.input).toEqual({ _tag: "field", prefix: "@", text: "" })
  })

  it("run a command in a shell with no field", () => {
    const sheet = runSheet("ls", "/work")
    expect(sheet).toMatchObject({ title: "Shell", request: "run", input: null })
    expect(JSON.parse(sheet.payload)).toEqual({ command: "ls", cwd: "/work" })
  })
})
