import fs from "node:fs"
import { expect, test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"

const SHOTS = process.env.SHOTS ?? "/tmp/mozaic-shots-agent-down"

test("An agent that can't start: asking shows the banner and the setup list in place of the field, and Try again brings the field back", async () => {
  fs.mkdirSync(SHOTS, { recursive: true })
  const you = profile("agent-down", { withoutClaude: true })
  try {
    await inWindow(you, async (page) => {
      const input = page.getByRole("textbox", { name: "Terminal input" })
      await input.click()
      await page.keyboard.type("@")
      const down = page.locator(".agent-down")
      await expect(async () => {
        if (await down.isVisible()) return
        await page.getByRole("textbox", { name: "Claude" }).fill("hello")
        await page.keyboard.press("Enter")
        await expect(down).toBeVisible({ timeout: 10_000 })
      }).toPass({ timeout: 120_000 })
      await expect(down.getByText("Your agent can't start yet")).toBeVisible({ timeout: 120_000 })
      await expect(down.getByText(/claude isn't on your login shell's PATH/)).toBeVisible()
      const list = down.getByRole("list", { name: "Your setup" })
      await expect(list).toBeVisible({ timeout: 120_000 })
      await expect(list.getByRole("button", { name: /^Install/ })).toBeVisible()
      await expect(page.getByRole("textbox", { name: "Claude" })).toHaveCount(0)
      await down.screenshot({ path: `${SHOTS}/agent-down.png`, scale: "css" })

      await down.getByRole("button", { name: "Try again" }).click()
      await expect(down).toHaveCount(0)
      await expect(page.getByRole("textbox", { name: "Claude" })).toBeVisible()
    })
  } finally {
    removed(you)
  }
})
