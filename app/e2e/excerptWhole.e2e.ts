import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, type Locator, type Page, type TestInfo, test } from "@playwright/test"
import { fakeClaude, focusedPanel, inWindow, profile, removed } from "./mozaic.ts"

const ASK = "Show me the sixty-second note"
const AIMED = 62
const FILE_SETTINGS = '[extensions."mozaic:file"]\ncode-from-claude = '
const JUST_THE_EXCERPT = '"just-the-excerpt"\n'

const shotsDir = (testInfo: TestInfo) => process.env.SHOTS ?? testInfo.outputPath("excerpt-whole")

const folderOfNotes = () => {
  const folder = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), "mz-notes-")))
  const rows = Array.from({ length: 100 }, (_, index) => `note ${index + 1}`)
  fs.writeFileSync(path.join(folder, "long.txt"), `${rows.join("\n")}\n`)
  return folder
}

const follow = async (link: Locator) => {
  const box = await link.boundingBox()
  if (!box) throw new Error("the path isn't on screen")
  await link.dispatchEvent("click", { clientX: box.x + box.width / 2, clientY: box.y + box.height / 2 })
}

const openedFromATurn = async (page: Page, folder: string) => {
  const input = page.getByRole("textbox", { name: "Terminal input" })
  await input.click()
  await page.keyboard.type(`cd '${folder}'`)
  await page.keyboard.press("Enter")
  await expect(page.getByText(path.basename(folder)).first()).toBeVisible({ timeout: 30_000 })
  await focusedPanel(page, page.locator("[data-panel]").filter({ has: input }))
  await input.click()
  await page.keyboard.type("@")
  await page.getByRole("textbox", { name: "Claude" }).fill(ASK)
  await page.keyboard.press("Enter")
  const link = page.locator("code.path", { hasText: `long.txt:${AIMED}` })
  await expect(link).toBeVisible({ timeout: 120_000 })
  await follow(link)
  const panel = page.locator('section[data-panel][aria-label*="long.txt"]')
  await expect(panel).toHaveCount(1)
  return focusedPanel(page, panel)
}

const run = async (testInfo: TestInfo, setting: string | null, use: (page: Page, panel: Locator) => Promise<void>) => {
  fs.mkdirSync(shotsDir(testInfo), { recursive: true })
  const folder = folderOfNotes()
  const claude = await fakeClaude(() => ({ text: `The note is at \`long.txt:${AIMED}\`.` }))
  const you = profile("excwhole", { api: claude.url })
  fs.writeFileSync(
    path.join(you.config, "settings.toml"),
    `[extensions."mozaic:agent"]\nopen-excerpts = false\n${setting === null ? "" : `\n${FILE_SETTINGS}${setting}`}`,
  )
  try {
    await inWindow(you, async (page) => use(page, await openedFromATurn(page, folder)))
  } finally {
    removed(you)
    fs.rmSync(folder, { recursive: true, force: true })
  }
}

test("Code from Claude opens as the whole file, scrolled to its lines and tinted, and a button shows just the excerpt", async () => {
  const testInfo = test.info()
  await run(testInfo, null, async (page, panel) => {
    await expect(panel.getByRole("button", { name: "Excerpt" })).toBeVisible()
    await expect(panel.locator(".cm-excerpt-bar")).toHaveCount(0)
    const tinted = panel.locator(".cm-line.cm-excerpt-line")
    await expect(tinted).toContainText(`note ${AIMED}`)
    await expect(tinted).toBeInViewport()
    await expect(panel.locator(".cm-line", { hasText: "note 1" }).first()).not.toBeInViewport()
    await page.screenshot({ path: path.join(shotsDir(testInfo), "whole-file.png") })

    await panel.getByRole("button", { name: "Excerpt" }).dispatchEvent("click")
    await expect(panel.getByRole("button", { name: "Whole file" })).toBeVisible()
    await expect(panel.locator(".cm-excerpt-bar").first()).toContainText("56 lines above")
    await expect(panel.locator(".cm-line", { hasText: "note 30" })).toHaveCount(0)
  })
})

test("Code from Claude opens just the excerpt when the setting says so", async () => {
  const testInfo = test.info()
  await run(testInfo, JUST_THE_EXCERPT, async (page, panel) => {
    await expect(panel.getByRole("button", { name: "Whole file" })).toBeVisible()
    await expect(panel.locator(".cm-excerpt-bar").first()).toContainText("56 lines above")
    await expect(panel.locator(".cm-line.cm-excerpt-line")).toContainText(`note ${AIMED}`)
    await expect(panel.locator(".cm-line", { hasText: "note 30" })).toHaveCount(0)
    await page.screenshot({ path: path.join(shotsDir(testInfo), "just-the-excerpt.png") })
  })
})
