import fs from "node:fs"
import path from "node:path"
import { expect, type Locator, type Page } from "@playwright/test"
import { askClaude } from "./chatTurn.ts"
import type { Answer, Asked } from "./mozaic.ts"

export const ASK = "Ask me later where this card lands"
export const QUESTION = "Which database should the new service use?"
export const BEFORE = "I will ask you something and carry on."
export const AFTER = "Carrying on while you decide."

const LONG = Array.from(
  { length: 40 },
  (_, at) => `Line ${at + 1} of what Claude kept doing while the question waited.`,
)

export const inlineAnswers = ({ prompt, toolResults }: Asked): Answer => {
  if (!prompt.includes(ASK)) return { text: "ok" }
  if (toolResults > 0) return { text: [AFTER, ...LONG].join("\n\n") }
  return {
    blocks: [
      { text: BEFORE },
      {
        tool: "mcp__mozaic-act__agent_ask_later",
        input: {
          header: "Database",
          question: QUESTION,
          options: [
            { label: "Postgres", description: "A server to run" },
            { label: "SQLite", description: "One file" },
          ],
          multiSelect: false,
        },
      },
    ],
  }
}

const below = async (page: Page, upper: string, lower: string) => {
  const [top, bottom] = [
    await page.getByText(upper).first().boundingBox(),
    await page.getByText(lower).first().boundingBox(),
  ]
  if (!top || !bottom) throw new Error(`no box for ${upper} or ${lower}`)
  return bottom.y > top.y
}

export const askedInline = async (page: Page, shots: string, chat: boolean) => {
  fs.mkdirSync(shots, { recursive: true })
  await askClaude(page, ASK)
  const card = page.locator("form[data-anchor]")
  await expect(card).toBeVisible({ timeout: 240_000 })
  await expect(page.getByText(`Line 40 of what Claude kept doing`)).toBeVisible({ timeout: 120_000 })
  expect(await below(page, BEFORE, QUESTION)).toBe(true)
  const cardBox = await card.boundingBox()
  const afterBox = await page.getByText(AFTER).first().boundingBox()
  if (!cardBox || !afterBox) throw new Error("no boxes")
  expect(afterBox.y).toBeGreaterThan(cardBox.y)
  const pointer = page.locator(".status-row").getByRole("button", { name: "1 question waiting" })
  await expect(pointer).toBeVisible()
  await page.screenshot({ path: path.join(shots, "strip.png"), scale: "css" })
  await pointer.click()
  await expect(card).toBeInViewport({ timeout: 10_000 })
  await expect(card).toBeFocused()
  await page.waitForTimeout(1_000)
  await page.screenshot({ path: path.join(shots, "scrolled.png"), scale: "css" })
  if (chat) await foldedPointer(page, shots, card)
  await card.getByRole("radio", { name: /SQLite/ }).click()
  await card.getByRole("button", { name: /^Answer/ }).click()
  await expect(pointer).toHaveCount(0, { timeout: 30_000 })
}

const foldedPointer = async (page: Page, shots: string, card: Locator) => {
  const turns = page.locator(".chat-turn")
  for (const [at, said] of ["one", "two", "three", "four", "five"].entries()) {
    await askClaude(page, said)
    await expect(turns).toHaveCount(at + 2, { timeout: 240_000 })
    await expect(page.locator(".status-row .progress-line.done")).toBeVisible({ timeout: 240_000 })
  }
  await expect(turns.first().locator(".chat-fold")).toHaveText("Show reply")
  await expect(card).toHaveCount(0)
  const pointer = page.locator(".status-row").getByRole("button", { name: "1 question waiting" })
  await expect(pointer).toBeVisible()
  await pointer.click()
  await expect(card).toBeInViewport({ timeout: 10_000 })
  await expect(card).toBeFocused()
  await expect(turns.first().locator(".chat-fold")).toHaveText("Hide reply")
  await page.waitForTimeout(1_000)
  await page.screenshot({ path: path.join(shots, "scrolled-from-folded.png"), scale: "css" })
}
