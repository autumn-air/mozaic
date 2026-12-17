import fs from "node:fs"
import path from "node:path"
import { expect, type Page, test } from "@playwright/test"
import { extensionsSidebar, inWindow, profile, removed } from "./mozaic.ts"

const NAME = "pr-watch"

const shotsOf = (dir: string) => async (page: Page, name: string) => {
  fs.mkdirSync(dir, { recursive: true })
  await page.screenshot({ path: path.join(dir, `${name}.png`) })
}

const sidebarShot = async (page: Page, dir: string, name: string) => {
  fs.mkdirSync(dir, { recursive: true })
  const box = await extensionsSidebar(page).boundingBox()
  await page.screenshot({ path: path.join(dir, `${name}.png`), clip: box ?? undefined })
}

test("Store shots: a picture of your own extension on its way to the store", async () => {
  const testInfo = test.info()
  const shot = shotsOf(process.env.SHOTS ?? testInfo.outputPath("store-shots"))
  const you = profile("store-shots")
  try {
    await inWindow(you, async (page) => {
      await page.getByRole("button", { name: "Extensions", exact: true }).click()
      const extensions = extensionsSidebar(page)
      await expect(extensions).toBeVisible()
      await extensions.getByRole("button", { name: "New extension" }).click()
      await extensions.getByRole("textbox", { name: "Name" }).fill(NAME)
      await shot(page, "store-01-new-extension")
      await extensions.getByRole("button", { name: "Create" }).click()

      const its = extensionsSidebar(page)
      const steps = its.getByRole("list").filter({ hasText: "Ready to share" })
      await expect(steps.getByText(/^Built in/)).toBeVisible({ timeout: 240_000 })
      await its.getByRole("button", { name: "Test", exact: true }).first().click()
      await expect(steps.getByText(/passed/)).toBeVisible({ timeout: 300_000 })
      await expect(its.getByRole("button", { name: "List it in the store…" })).toBeVisible()
      await expect(steps.getByText(/^Missing:|^Not checked yet/)).toBeVisible({ timeout: 120_000 })
      await sidebarShot(page, process.env.SHOTS ?? testInfo.outputPath("store-shots"), "store-02-on-its-way")
    })
  } finally {
    removed(you)
    console.log(`store shots: ${process.env.SHOTS ?? testInfo.outputPath("store-shots")}`)
  }
})
