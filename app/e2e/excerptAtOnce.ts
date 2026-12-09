import fs from "node:fs"
import path from "node:path"
import { expect, type Locator, type Page } from "@playwright/test"
import { project } from "./languageServers.ts"
import { focusedPanel, type Profile } from "./mozaic.ts"
import { tool } from "./tools.ts"

const LONG_LINES = 100
const AIMED = 62
const CHANGED = 60

const notes = () => Array.from({ length: LONG_LINES }, (_, index) => `note ${index + 1}`)

const written = (file: string, rows: readonly string[]) => fs.writeFileSync(file, `${rows.join("\n")}\n`)

const openAt = async (page: Page, you: Profile, file: string, line: number) => {
  const terminal = await page.locator("section[data-panel]").first().getAttribute("data-panel")
  await tool(you, "acts", "file_open_at", { path: file, line, terminal: terminal?.replace(/^panel:/, "") })
  const panel = page.locator(`section[data-panel][aria-label*="${path.basename(file)}"]`)
  await expect(panel).toHaveCount(1)
  return focusedPanel(page, panel)
}

const excerptShown = async (panel: Locator) => {
  await expect(panel.getByRole("button", { name: "Whole file" })).toBeVisible()
  await expect(panel.locator(".cm-excerpt-bar").first()).toContainText("56 lines above")
  await expect(panel.locator(".cm-line.cm-excerpt-line")).toContainText(`note ${AIMED}`)
  await expect(panel.locator(".cm-line", { hasText: "note 30" })).toHaveCount(0)
}

export const excerptAtOnce = async (page: Page, you: Profile) => {
  const made = project(you)
  const file = path.join(made.folder, "long.fake")
  written(file, notes())
  try {
    const panel = await openAt(page, you, file, AIMED)
    await excerptShown(panel)

    const changed = notes()
    changed[CHANGED - 1] = "note sixty, changed"
    written(file, changed)
    await expect(panel.locator(".cm-line", { hasText: "note sixty, changed" })).toHaveCount(1)
    await excerptShown(panel)

    await openAt(page, you, made.file, 2)
    await expect(page.locator(`section[data-panel][aria-label*="long.fake"]`)).toHaveCount(0)
    await excerptShown(await openAt(page, you, file, AIMED))
  } finally {
    fs.rmSync(file, { force: true })
    for (const left of [made.file, made.log, made.wrapper, made.missing, made.library]) fs.rmSync(left, { force: true })
    fs.rmdirSync(made.folder)
  }
}

export default (page: Page, you: Profile) => excerptAtOnce(page, you)
