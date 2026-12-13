import fs from "node:fs"
import { expect, type Page } from "@playwright/test"
import { openPalette, type Profile } from "./mozaic.ts"

export const welcomeAsks = async (page: Page, you: Profile, folder: string, shots?: string) => {
  page.setDefaultTimeout(60_000)
  const typing = await openPalette(page)
  await typing.fill("welcome")
  await page
    .getByRole("option", { name: /^Show Welcome/ })
    .first()
    .click()
  const welcome = page.locator('[data-panel="app:welcome"]')
  await expect(welcome).toBeVisible()

  const first = welcome.getByRole("combobox", { name: "Your first project" })
  await expect(first).toBeVisible()
  await first.fill(folder)
  await first.press("Enter")
  await expect(first).toHaveValue(folder)

  await welcome.getByRole("button", { name: /^Theme/ }).click()
  await page.getByRole("menuitemradio", { name: /Latte/ }).first().click()
  await expect
    .poll(() => fs.readFileSync(`${you.config}/settings.toml`, "utf8"), { timeout: 120_000 })
    .toMatch(/theme\s*=\s*"latte"/)

  await expect(welcome.getByRole("button", { name: /^Terminal font/ })).toBeVisible()
  await expect(welcome.getByRole("spinbutton", { name: "Text size" })).toBeVisible()
  await expect(welcome.getByText("Your agent", { exact: true })).toBeVisible()
  await expect(welcome.getByRole("textbox", { name: "What should it do?" })).toHaveValue(/^Make me an extension that /)
  const ask = welcome.locator(".welcome-build").getByRole("button", { name: "Ask your agent" })
  await ask.scrollIntoViewIfNeeded()
  await expect(ask).toBeVisible()
  if (shots) await welcome.screenshot({ path: `${shots}/welcome.png` })
}
