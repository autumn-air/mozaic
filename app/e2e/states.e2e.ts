import { expect, test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"

test("States: a listing with nothing in it draws the empty block, its first sentence as the title", async () => {
  const you = profile("states")
  try {
    await inWindow(you, async (page) => {
      await page.getByRole("navigation", { name: "Left rail" }).getByRole("button", { name: "Sketches" }).click()
      const left = page.getByRole("complementary", { name: "Left sidebar" })
      const empty = left.locator(".kit-empty")
      await expect(empty.locator("b")).toHaveText("No sketches yet")
      await expect(empty.locator(".kit-empty-detail")).toHaveText(
        "Ask your agent to draw one, or save one in your sketches folder.",
      )
      await expect(left.locator(".kit-skeleton")).toHaveCount(0)
    })
  } finally {
    removed(you)
  }
})
