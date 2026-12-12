import fs from "node:fs"
import path from "node:path"
import { expect, type Locator, type Page } from "@playwright/test"
import type { Profile } from "./mozaic.ts"
import { menuCommand } from "./mozaic.ts"
import { tool } from "./tools.ts"

const field = (page: Page) => page.getByPlaceholder(/^Type a command/)

const inbox = (page: Page) => page.getByRole("button", { name: /^Inbox/ })

export const onTop = (box: Locator) =>
  box.evaluate((element) => {
    const { x, y, width, height } = element.getBoundingClientRect()
    const hit = document.elementFromPoint(x + width / 2, y + height / 2)
    return hit !== null && element.contains(hit)
  })

export const shotsTo = (page: Page, shots?: string) => async (name: string) => {
  if (!shots) return
  fs.mkdirSync(shots, { recursive: true })
  await page.screenshot({ path: path.join(shots, `${name}.png`) })
}

export const layerOrder = async (page: Page, shots?: string) => {
  const shot = shotsTo(page, shots)
  await expect(page.locator(".canvas")).toBeVisible()
  await inbox(page).focus()
  await page.keyboard.press("Enter")
  const listing = page.getByRole("dialog", { name: "Inbox" })
  await expect(listing).toBeVisible()
  await shot("layers-inbox")

  await menuCommand(page, "find-anything")
  await expect(field(page)).toBeFocused()
  await expect(listing).toBeVisible()
  await expect.poll(() => onTop(page.getByRole("dialog", { name: "Command palette" }))).toBe(true)
  await shot("layers-palette-over-inbox")

  await page.keyboard.press("Escape")
  await expect(field(page)).toHaveCount(0)
  await expect(listing).toBeVisible()

  await page.keyboard.press("Escape")
  await expect(listing).toHaveCount(0)
  await expect(inbox(page)).toBeFocused()
}

export const confirmOverMenu = async (page: Page, you: Profile, shots?: string) => {
  const shot = shotsTo(page, shots)
  await expect(page.locator(".canvas")).toBeVisible()
  await tool(you, "acts", "workspace_create_workspace", { name: "Scratch" })
  const row = page.getByRole("button", { name: /Main/ }).first()
  await row.click({ button: "right" })
  await expect(page.getByRole("menu").first()).toBeVisible()
  await page.getByRole("menuitem", { name: "Close workspace…" }).click()
  const alert = page.getByRole("alertdialog", { name: /^Close Main/ })
  await expect(alert).toBeVisible()
  await expect.poll(() => onTop(alert)).toBe(true)
  await shot("layers-confirm")
  await page.keyboard.press("Escape")
  await expect(alert).toHaveCount(0)
  await expect(row).toBeVisible()
}
