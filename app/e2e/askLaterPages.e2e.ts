import fs from "node:fs"
import path from "node:path"
import { expect, test } from "@playwright/test"
import { fakeClaude, inWindow, profile, removed } from "./mozaic.ts"

const option = (label: string) => ({ label, description: `${label} it` })
const asked = (header: string, question: string) => ({
  header,
  question,
  options: [option("Yes"), option("No")],
  multiSelect: false,
})

test("Ask later together: two questions are one card with pages, Next and Previous, before and after one is answered", async () => {
  const shots = process.env.SHOTS ?? "/tmp/mozaic-shots-ask-later-pages"
  fs.mkdirSync(shots, { recursive: true })
  const claude = await fakeClaude(async ({ toolResults }) => {
    if (toolResults > 0) {
      await new Promise((resolve) => setTimeout(resolve, 6_000))
      return { text: "Carrying on while you decide." }
    }
    return {
      tool: "mcp__mozaic-act__agent_ask_later_all",
      input: { questions: [asked("Database", "Which database?"), asked("Cache", "Add a cache?")] },
    }
  })
  const you = profile("ask-later-pages", { api: claude.url })
  try {
    await inWindow(you, async (page) => {
      await page.getByRole("textbox", { name: "Terminal input" }).click()
      await page.keyboard.type("@")
      const field = page.getByRole("textbox", { name: "Claude" })
      await expect(field).toBeVisible({ timeout: 120_000 })
      await field.fill("Ask me two things")
      await page.keyboard.press("Enter")
      const next = page.getByRole("button", { name: "Next" })
      await expect(next).toBeVisible({ timeout: 240_000 })
      await expect(page.getByText("1 of 2")).toBeVisible()
      await expect(page.getByRole("button", { name: /^Answer/ })).toHaveCount(1)
      await next.click()
      await expect(page.getByText("2 of 2")).toBeVisible()
      await expect(page.getByRole("button", { name: /^Answer/ })).toHaveCount(1)
      await page.screenshot({ path: path.join(shots, "second-page.png") })
      await page.getByRole("radio", { name: /Yes/ }).first().click()
      await page
        .getByRole("button", { name: /^Answer/ })
        .first()
        .click()
      await expect(page.getByText("Carrying on while you decide.")).toBeVisible({ timeout: 90_000 })
      await page.screenshot({ path: path.join(shots, "after-answer.png") })
      await expect(page.getByText(/of 2$/)).toBeVisible()
      await expect(page.getByRole("button", { name: "Previous" })).toBeVisible()
    })
  } finally {
    await claude.close()
    removed(you)
  }
})
