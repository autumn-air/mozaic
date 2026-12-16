import fs from "node:fs"
import path from "node:path"
import { expect, test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"

const BUILT = path.resolve(import.meta.dirname, "../..", process.env.MOZAIC_BUILT ?? "target/e2e")

test("Problem: a page that can't draw gets a card with its details, and Try again asks again", async () => {
  const you = profile("problem")
  fs.cpSync(path.join(BUILT, "fixtures/extensions/problem"), path.join(you.config, "extensions/problem"), {
    recursive: true,
  })
  try {
    await inWindow(you, async (page) => {
      await page
        .getByRole("navigation", { name: "Left rail" })
        .getByRole("button", { name: "Broken page", exact: true })
        .click()
      const left = page.getByRole("complementary", { name: "Left sidebar" })
      const card = left.getByRole("alert")
      await expect(card.locator(".kit-error-line")).toHaveText("Broken page couldn't draw this page")
      await card.getByText("Details", { exact: true }).click()
      await expect(card.locator(".kit-error-details")).toContainText("wasm trap")
      await expect(card.getByRole("button", { name: "Copy", exact: true })).toBeVisible()
      await card.getByRole("button", { name: "Try again" }).click()
      await expect(card.locator(".kit-error-line")).toHaveText("Broken page couldn't draw this page")
      await expect(card.getByRole("button", { name: "Try again" })).toBeVisible()
    })
  } finally {
    removed(you)
  }
})
