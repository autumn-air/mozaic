import { expect, type Page } from "@playwright/test"
import { shotsTo } from "./layerOrder.ts"
import { openPalette } from "./mozaic.ts"

const openSettings = async (page: Page) => {
  const typing = await openPalette(page)
  await typing.fill("settings")
  await page
    .getByRole("option", { name: /^Settings…/ })
    .first()
    .click()
  const dialog = page.getByRole("dialog", { name: "Settings" })
  await expect(dialog).toBeVisible()
  return dialog
}

export const settingForms = async (page: Page, shots?: string) => {
  const shot = shotsTo(page, shots)
  await expect(page.locator(".canvas")).toBeVisible()
  const dialog = await openSettings(page)
  const search = dialog.getByRole("textbox", { name: "Search settings" })

  await search.fill("effort")
  const effort = dialog.getByRole("button", { name: /^Effort: High/ })
  await expect(effort).toBeVisible()
  await effort.click()
  await expect(page.getByRole("menuitemradio", { name: "Max" })).toBeVisible()
  await shot("effort")
  await page.getByRole("menuitemradio", { name: "Extra high" }).click()
  await expect(dialog.getByRole("button", { name: /^Effort: Extra high/ })).toBeVisible()
}

export default (page: Page) => settingForms(page, process.env.SETTING_FORMS_SHOTS)
