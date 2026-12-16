import { expect, test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"

test("Workspaces: New workspace in the sidebar makes a workspace and lists it", async () => {
  const you = profile("new-workspace")
  try {
    await inWindow(you, async (page) => {
      const left = page.getByRole("complementary", { name: "Left sidebar" })
      await expect(left).toBeVisible({ timeout: 60_000 })
      await left.getByRole("button", { name: "New workspace" }).click()
      await page.getByPlaceholder("Name").fill("Picture book")
      await page.keyboard.press("Enter")
      await expect(left.getByText("Picture book")).toBeVisible({ timeout: 20_000 })
      await expect(left.getByText(/nothing answers/)).toHaveCount(0)
    })
  } finally {
    removed(you)
  }
})
