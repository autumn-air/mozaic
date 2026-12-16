// @vitest-environment jsdom
import { describe, expect, it } from "vitest"
import { bottomSpot, decodeClaudeWanted, groupOf, isClaudeWanted } from "../src/renderer/claudeTerminal.ts"

const held = {
  groups: [{ group: "g:one", panels: ["panel:claude", "panel:file"] }],
  panels: ["panel:claude", "panel:file", "panel:new"],
  placed: [
    { panel: "panel:claude", x: 0, y: 0, w: 700, h: 400 },
    { panel: "panel:file", x: 740, y: 0, w: 500, h: 600 },
    { panel: "panel:new", x: 1280, y: 0, w: 720, h: 460 },
  ],
}

describe("a terminal opened for Claude", () => {
  it("reads what the agent asks the window for", () => {
    const payload = JSON.stringify({ ticket: "t:1", beside: "panel:claude", goes: "idleElseBeside" })
    expect(decodeClaudeWanted(payload)).toEqual({ ticket: "t:1", beside: "panel:claude", goes: "idleElseBeside" })
    expect(isClaudeWanted("mozaic:agent/claude-wanted")).toBe(true)
    expect(isClaudeWanted("mozaic:workspace/template-asked")).toBe(false)
  })

  it("joins the group the panel it opened beside is in", () => {
    expect(groupOf(held, "panel:claude")).toBe("g:one")
    expect(groupOf(held, "panel:new")).toBeUndefined()
  })

  it("docked at the bottom sits under every other panel and takes its own height", () => {
    expect(bottomSpot(held, "panel:new")).toEqual({ x: 0, y: 640, w: 1240, h: 460 })
  })
})
