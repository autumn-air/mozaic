import fs from "node:fs"
import path from "node:path"
import { expect, type Page } from "@playwright/test"
import { openedInbox } from "./inbox.ts"

const CARRIED = "Claude carried on; your answer goes to it as a message."

export const QUESTION = "Which database should the new service use?"

export const askLater = async (page: Page, shots: string) => {
  fs.mkdirSync(shots, { recursive: true })
  await page.getByRole("textbox", { name: "Terminal input" }).click()
  await page.keyboard.type("@")
  const field = page.getByRole("textbox", { name: "Claude" })
  await expect(field).toBeVisible({ timeout: 120_000 })
  await field.fill("Ask me which database to use")
  await page.keyboard.press("Enter")
  const line = page.getByText(CARRIED)
  await expect(line).toBeVisible({ timeout: 240_000 })
  await expect(page.getByText("Carrying on while you decide.")).toBeVisible({ timeout: 60_000 })
  const card = page.locator(".turn, article, section[data-panel]").filter({ has: line }).last()
  await card.screenshot({ path: path.join(shots, "terminal-card.png"), scale: "css" })
  const inbox = await openedInbox(page)
  await expect(inbox.getByText(QUESTION)).toBeVisible({ timeout: 30_000 })
  await expect(inbox.getByRole("button", { name: "Skip" })).toBeVisible()
  await inbox.screenshot({ path: path.join(shots, "inbox-row.png"), scale: "css" })
  await inbox.getByRole("button", { name: "SQLite" }).click()
  await expect(page.getByText("Told SQLite.")).toBeVisible({ timeout: 240_000 })
  await expect(line).toHaveCount(0)
}
