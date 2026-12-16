import fs from "node:fs"
import path from "node:path"
import { expect, type Page } from "@playwright/test"
import type { Profile } from "./mozaic.ts"

const BUILT = path.resolve(import.meta.dirname, "../..", process.env.MOZAIC_BUILT ?? "target/e2e")

export default async (page: Page, you: Profile) => {
  fs.cpSync(path.join(BUILT, "fixtures/extensions/unfold"), path.join(you.config, "extensions/unfold"), {
    recursive: true,
  })
  await page
    .getByRole("navigation", { name: "Left rail" })
    .getByRole("button", { name: "Today list", exact: true })
    .click()
  const left = page.getByRole("complementary", { name: "Left sidebar" })
  const build = left.getByRole("button", { name: "Fix the build", exact: true })
  await expect(build).toHaveAttribute("aria-expanded", "false")
  await build.click()
  await expect(build).toHaveAttribute("aria-expanded", "true")
  await expect(left.getByText("All 12 checks pass")).toBeVisible()
  await left.getByRole("button", { name: "Review the notes", exact: true }).click()
  await expect(left.getByText("no detail for this row yet")).toBeVisible()
  await build.click()
  await expect(left.getByText("All 12 checks pass")).toHaveCount(0)
}
