import fs from "node:fs"
import path from "node:path"
import { expect, type Locator, type Page } from "@playwright/test"
import { project, wordCenter } from "./languageServers.ts"
import { focusedPanel, type Profile } from "./mozaic.ts"
import { tool } from "./tools.ts"

const LONG_LINES = 100
const USE_NEAR = 62
const USE_TOP = 63

const longFile = (folder: string) => {
  const file = path.join(folder, "long.fake")
  const rows = Array.from({ length: LONG_LINES }, (_, index) => `note ${index + 1}`)
  rows[0] = "define top"
  rows[USE_NEAR - 2] = "define near"
  rows[USE_NEAR - 1] = "use near"
  rows[USE_TOP - 1] = "use top"
  fs.writeFileSync(file, `${rows.join("\n")}\n`)
  return file
}

const longPanels = (page: Page) => page.locator('section[data-panel][aria-label*="long.fake"]')

const pressDefinition = async (page: Page, panel: Locator, row: string, word: string) => {
  const line = panel.locator(".cm-line", { hasText: row })
  await line.scrollIntoViewIfNeeded()
  const at = await wordCenter(line, word)
  await page.mouse.click(at.x, at.y)
  await page.keyboard.press("End")
  await page.keyboard.press("ArrowLeft")
  await page.keyboard.press("F12")
}

export const excerptDefinition = async (page: Page, you: Profile) => {
  const made = project(you)
  const file = longFile(made.folder)
  try {
    const terminal = await page.locator("section[data-panel]").first().getAttribute("data-panel")
    await tool(you, "acts", "file_open_at", { path: file, line: USE_NEAR, terminal: terminal?.replace(/^panel:/, "") })
    const id = await longPanels(page).first().getAttribute("data-panel")
    const panel = await focusedPanel(page, `${id}`)
    const toggle = panel.getByRole("button", { name: "Whole file" })
    await expect(toggle).toBeVisible()
    await toggle.dispatchEvent("click")
    await panel.getByRole("button", { name: "Excerpt" }).dispatchEvent("click")
    await expect(panel.locator(".cm-line", { hasText: "note 30" })).toHaveCount(0)

    await expect(async () => {
      await pressDefinition(page, panel, "use near", "near")
      await expect(panel.locator(".cm-activeLine")).toContainText("define near", { timeout: 2_000 })
    }).toPass()
    await expect(longPanels(page)).toHaveCount(1)
    await expect(toggle).toBeVisible()
    await expect(panel.locator(".cm-line", { hasText: "note 30" })).toHaveCount(0)

    await toggle.dispatchEvent("click")
    const back = panel.getByRole("button", { name: "Excerpt" })
    await expect(back).toBeVisible()
    await pressDefinition(page, panel, "use top", "top")
    await expect(panel.locator(".cm-activeLine")).toContainText("define top")
    await expect(longPanels(page)).toHaveCount(1)
    await expect(back).toBeVisible()
    await expect(panel.locator(".cm-line", { hasText: "note 30" })).toHaveCount(1)

    await back.dispatchEvent("click")
    await expect(toggle).toBeVisible()
    await expect(panel.locator(".cm-line", { hasText: "note 30" })).toHaveCount(0)
    await pressDefinition(page, panel, "use top", "top")
    await expect(longPanels(page)).toHaveCount(2)
    await expect(toggle).toBeVisible()
    await expect(panel.locator(".cm-line", { hasText: "note 30" })).toHaveCount(0)
    await expect(longPanels(page).nth(1).locator(".cm-activeLine")).toContainText("define top")
  } finally {
    fs.rmSync(file, { force: true })
    for (const left of [made.file, made.log, made.wrapper, made.missing, made.library]) fs.rmSync(left, { force: true })
    fs.rmdirSync(made.folder)
  }
}

export default (page: Page, you: Profile) => excerptDefinition(page, you)
