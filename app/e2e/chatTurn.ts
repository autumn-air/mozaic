import fs from "node:fs"
import path from "node:path"
import { expect, type Page } from "@playwright/test"
import { type Answer, type Asked, focusedPanel, type Profile } from "./mozaic.ts"

export const ASK = "Run the tests and tell me what fails"
export const ANSWER = "All 214 tests pass on your machine, so nothing fails here."

export const claudeAnswers = ({ prompt, toolResults }: Asked): Answer => {
  if (!prompt.includes(ASK)) return { text: "ok" }
  if (toolResults === 0) return { tool: "Bash", input: { command: "echo 214 passed", description: "Run the tests" } }
  if (toolResults === 1)
    return { tool: "Bash", input: { command: "node --version", description: "Check the Node version" } }
  return { text: ANSWER }
}

export const withLayout = (you: Profile, layout: "chat" | "cards") =>
  fs.writeFileSync(path.join(you.config, "settings.toml"), `[extensions."mozaic:agent"]\nturn-layout = "${layout}"\n`)

export const askClaude = async (page: Page, said: string) => {
  const field = page.getByRole("textbox", { name: "Claude" })
  if (!(await field.isVisible())) {
    const input = page.getByRole("textbox", { name: "Terminal input" })
    await focusedPanel(page, page.locator("[data-panel]").filter({ has: input }))
    await input.click()
    await page.keyboard.type("@")
  }
  await field.fill(said)
  await page.keyboard.press("Enter")
}

export const workThroughTools = async (page: Page) => {
  const answer = page.getByText(ANSWER)
  await expect(async () => {
    const button = page.getByRole("button", { name: /^(Yes|Allow|Allow once)$/ }).first()
    if (await button.isVisible()) await button.click()
    await expect(answer).toBeVisible({ timeout: 1_000 })
  }).toPass({ timeout: 240_000, intervals: [500] })
}

export const asChat = async (page: Page, shots: string) => {
  fs.mkdirSync(shots, { recursive: true })
  await askClaude(page, ASK)
  await workThroughTools(page)
  const turn = page.locator(".chat-turn")
  await expect(turn).toHaveCount(1)
  const bubble = turn.locator(".chat-bubble")
  await expect(bubble).toHaveText(ASK)
  const [said, shown] = [await bubble.boundingBox(), await page.locator(".blocks").boundingBox()]
  if (!said || !shown) throw new Error("no boxes")
  expect(said.x + said.width / 2).toBeGreaterThan(shown.x + shown.width / 2)
  await expect(page.locator(".block-header")).toHaveCount(0)
  await expect(page.locator(".chapter")).toHaveCount(0)
  await expect(turn.locator(".chip")).toHaveCount(0)
  await expect(turn.locator(".run-summary")).toHaveText("Ran 2 commands")
  await page.screenshot({ path: path.join(shots, "chat.png"), scale: "css" })
}

export const asCards = async (page: Page, shots: string) => {
  fs.mkdirSync(shots, { recursive: true })
  await askClaude(page, ASK)
  await workThroughTools(page)
  await expect(page.locator(".chat-turn")).toHaveCount(0)
  await expect(page.locator(".block-header").first()).toBeVisible()
  await expect(page.locator(".chapter")).toHaveCount(1)
  await page.screenshot({ path: path.join(shots, "cards.png"), scale: "css" })
}
