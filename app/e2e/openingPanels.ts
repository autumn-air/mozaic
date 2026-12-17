import fs from "node:fs"
import path from "node:path"
import { expect, type Page } from "@playwright/test"
import { openFile, openingPanels, problemsShown, project, wordCenter } from "./languageServers.ts"
import type { Profile } from "./mozaic.ts"
import { tool } from "./tools.ts"

const libraryPanels = (page: Page) => page.locator('section[data-panel]:not([role="dialog"])[aria-label*="lib.fake"]')

export const openingPanelsFlow = async (page: Page, you: Profile, shots?: string) => {
  const made = project(you)
  try {
    openingPanels(you, { definitions: "peek" })
    const panel = await openFile(page, you, made.file)
    await problemsShown(panel)
    const line = panel.locator(".cm-line", { hasText: "use lib.fake shout" })
    const at = await wordCenter(line, "shout")

    await page.mouse.click(at.x, at.y)
    await page.keyboard.press("F12")
    const peek = page.getByRole("dialog", { name: "lib.fake · line 3" })
    await expect(peek).toBeVisible()
    await expect(peek.locator(".cm-activeLine")).toContainText("define shout")
    await expect(libraryPanels(page)).toHaveCount(0)
    const card = await peek.boundingBox()
    const canvas = await page.locator(".workspace-body").boundingBox()
    expect(card && canvas).toBeTruthy()
    if (card && canvas) {
      expect(card.x).toBeGreaterThanOrEqual(canvas.x)
      expect(card.y).toBeGreaterThanOrEqual(canvas.y)
      expect(card.x + card.width).toBeLessThanOrEqual(canvas.x + canvas.width)
      expect(card.y + card.height).toBeLessThanOrEqual(canvas.y + canvas.height)
    }
    if (shots) {
      fs.mkdirSync(shots, { recursive: true })
      await page.screenshot({ path: path.join(shots, "peek.png") })
    }

    await page.keyboard.press("Escape")
    await expect(peek).toHaveCount(0)

    openingPanels(you, { definitions: "replace" })
    const id = await panel.getAttribute("data-panel")
    const here = page.locator(`section[data-panel="${id}"]`)
    await page.getByRole("button", { name: "Fit all panels" }).click()
    const again = await wordCenter(here.locator(".cm-line", { hasText: "use lib.fake shout" }), "shout")
    await page.mouse.click(again.x, again.y)
    await page.keyboard.press("F12")
    await expect(here).toHaveAttribute("aria-label", /lib\.fake/)
    await expect(libraryPanels(page)).toHaveCount(1)
    const back = here.getByRole("button", { name: "Back" })
    await expect(back).toBeEnabled()
    if (shots) await page.screenshot({ path: path.join(shots, "back.png") })
    await page.keyboard.press("Meta+[")
    await expect(here).toHaveAttribute("aria-label", /sample\.fake/)
    await expect(here.getByRole("button", { name: "Forward" })).toBeEnabled()
    await page.keyboard.press("Meta+]")
    await expect(here).toHaveAttribute("aria-label", /lib\.fake/)
    await back.click()
    await expect(here).toHaveAttribute("aria-label", /sample\.fake/)

    const spot = await wordCenter(here.locator(".cm-line", { hasText: "use lib.fake shout" }), "shout")
    await page.keyboard.down("Meta")
    await page.keyboard.down("Alt")
    await page.mouse.click(spot.x, spot.y)
    await page.keyboard.up("Alt")
    await page.keyboard.up("Meta")
    await expect(libraryPanels(page)).toHaveCount(1)
    await expect(peek).toHaveCount(0)
  } finally {
    for (const left of [made.file, made.log, made.wrapper, made.missing, made.library]) fs.rmSync(left, { force: true })
    fs.rmdirSync(made.folder)
  }
}

export const peekStaysInItsWorkspaceFlow = async (page: Page, you: Profile, shots?: string) => {
  const made = project(you)
  try {
    openingPanels(you, { definitions: "peek" })
    const panel = await openFile(page, you, made.file)
    await problemsShown(panel)
    const at = await wordCenter(panel.locator(".cm-line", { hasText: "use lib.fake shout" }), "shout")
    await page.mouse.click(at.x, at.y)
    await page.keyboard.press("F12")
    const peek = page.getByRole("dialog", { name: "lib.fake · line 3" })
    await expect(peek).toBeVisible()
    await tool(you, "acts", "workspace_create_workspace", { name: "Elsewhere" })
    await page
      .getByRole("button", { name: /Elsewhere/ })
      .first()
      .click()
    await expect(peek).toHaveCount(0)
    await expect(page.getByRole("dialog")).toHaveCount(0)
    await page.getByRole("button", { name: /Main/ }).first().click()
    await expect(peek).toBeVisible()
    await expect(peek).toContainText("define shout")
    if (shots) await page.screenshot({ path: path.join(shots, "peek-back.png") })
    await page.keyboard.press("Escape")
    await expect(peek).toHaveCount(0)
  } finally {
    for (const left of [made.file, made.log, made.wrapper, made.missing, made.library]) fs.rmSync(left, { force: true })
    fs.rmdirSync(made.folder)
  }
}

export default (page: Page, you: Profile) => openingPanelsFlow(page, you, process.env.OPENING_PANELS_SHOTS)
