import { expect, type Locator, type Page, test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"

const middle = async (over: Locator) => {
  const box = await over.boundingBox()
  if (!box) throw new Error("it isn't on screen")
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 }
}

const dragged = async (page: Page, from: Locator, to: Locator) => {
  const start = await middle(from)
  const end = await middle(to)
  await page.mouse.move(start.x, start.y)
  await page.mouse.down()
  await page.mouse.move(end.x, end.y, { steps: 8 })
  await page.mouse.up()
}

const filesIn = (page: Page, side: "Left" | "Right") =>
  page.getByRole("complementary", { name: `${side} sidebar` }).getByRole("button", { name: "Close Files" })

test("Rails: a file panel docked on the left or right rail is on that side after the window reloads", async () => {
  const you = profile("rail-side")
  try {
    await inWindow(you, async (page) => {
      await expect(filesIn(page, "Left")).toBeVisible({ timeout: 60_000 })

      await dragged(
        page,
        page.getByRole("button", { name: "Files", exact: true }),
        page.locator('nav[data-zone="right"]'),
      )
      await expect(filesIn(page, "Right")).toBeVisible()
      await page.waitForTimeout(1_000)
      await page.reload()
      await expect(filesIn(page, "Right")).toBeVisible({ timeout: 60_000 })
      await expect(filesIn(page, "Left")).toHaveCount(0)

      await dragged(
        page,
        page.getByRole("button", { name: "Files", exact: true }),
        page.locator('nav[data-zone="left"]'),
      )
      await expect(filesIn(page, "Left")).toBeVisible()
      await page.waitForTimeout(1_000)
      await page.reload()
      await expect(filesIn(page, "Left")).toBeVisible({ timeout: 60_000 })
      await expect(filesIn(page, "Right")).toHaveCount(0)
    })
  } finally {
    removed(you)
  }
})
