import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, type Page } from "@playwright/test"
import type { Profile } from "./mozaic.ts"
import { tool } from "./tools.ts"

const named = (page: Page, name: string) => page.locator(`section[data-panel][aria-label="${name}"]`)

const typeLine = async (page: Page, line: string) => {
  await page.getByRole("textbox", { name: "Terminal input" }).click()
  await page.keyboard.type(line)
  await page.keyboard.press("Enter")
}

export const shellFollowsItsFolder = async (page: Page, you: Profile, shots: string) => {
  fs.mkdirSync(shots, { recursive: true })
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "mz-names-"))
  const folder = path.join(root, "lakes-api")
  fs.mkdirSync(folder)
  try {
    const panel = (await page.locator("section[data-panel]").first().getAttribute("data-panel")) ?? ""
    await typeLine(page, `cd '${folder}'`)
    await expect(named(page, "lakes-api")).toBeVisible({ timeout: 60_000 })
    await expect(async () => {
      expect(await tool(you, "reads", "agent_agents", { terminal: panel })).toContain("lakes-api")
    }).toPass()
    await page.screenshot({ path: path.join(shots, "shell-in-folder.png"), scale: "css" })
    await tool(you, "acts", "workspace_rename_panel", { panel, name: "Mine" })
    await expect(named(page, "Mine")).toBeVisible({ timeout: 30_000 })
    await typeLine(page, "cd /")
    await page.waitForTimeout(1_500)
    await expect(named(page, "Mine")).toBeVisible()
    await tool(you, "acts", "workspace_rename_panel", { panel })
    await expect(named(page, "Mine")).toHaveCount(0, { timeout: 30_000 })
    await expect(named(page, "lakes-api")).toHaveCount(0)
    await page.screenshot({ path: path.join(shots, "shell-in-root.png"), scale: "css" })
  } finally {
    fs.rmSync(root, { recursive: true, force: true })
  }
}
