import { expect, test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"

test("Settings… in the Mozaic menu opens Settings once, from a terminal too", async () => {
  const you = profile("menu-settings")
  try {
    await inWindow(you, async (page) => {
      const dialog = page.getByRole("dialog", { name: "Settings" })
      await expect(dialog).toHaveCount(0)
      await page.evaluate(() => window.postMessage({ menu: "open-settings" }, "*"))
      await expect(dialog).toBeVisible()
      await expect(dialog).toHaveCount(1)
    })
  } finally {
    removed(you)
  }
})
