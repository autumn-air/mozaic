import { expect, type Page } from "@playwright/test"
import type { Profile } from "./mozaic.ts"
import { tool } from "./tools.ts"

export const claudeInName = async (page: Page, you: Profile) => {
  const section = page.locator("section[data-panel]").first()
  const panel = await section.getAttribute("data-panel")
  if (!panel) throw new Error("no terminal on screen")
  await tool(you, "acts", "workspace_rename_panel", { panel, name: "Lakes board" })
  await expect(async () => {
    expect(await tool(you, "reads", "agent_agents", { terminal: panel })).toContain("Lakes board")
  }).toPass()
  await tool(you, "acts", "workspace_rename_panel", { panel })
  await expect(async () => {
    expect(await tool(you, "reads", "agent_agents", { terminal: panel })).not.toContain("Lakes board")
  }).toPass()
}
