import fs from "node:fs"
import path from "node:path"
import { expect, type Page } from "@playwright/test"
import { askClaude } from "./chatTurn.ts"
import type { Answer, Asked } from "./mozaic.ts"

export const BUSY_ASK = "Why does the build fail on CI but not on my machine?"
export const HELPER_MARK = "HELPER-READS-THE-CI-LOG"
export const HELPER = "Read the CI log"
export const QUESTION = "Which should change?"
export const PICK = "Move CI to 22"
export const STEER = "Also check whether the lockfile changed"
export const FINAL = "The lockfile has not changed since the last green run."

export const busyAnswers = ({ prompt, toolResults }: Asked): Answer => {
  if (prompt.includes(HELPER_MARK)) return { text: "Install failed: EBADENGINE, Node 20 against >=22." }
  if (!prompt.includes(BUSY_ASK)) return { text: "ok" }
  if (toolResults === 0)
    return {
      blocks: [
        {
          text: "Node differs between the two. I'll have a helper read the last CI log while I check the local version.",
        },
        {
          tool: "Agent",
          input: { description: HELPER, prompt: `Read the CI log ${HELPER_MARK}`, subagent_type: "general-purpose" },
        },
        { tool: "Bash", input: { command: "node --version", description: "Check the local Node version" } },
      ],
    }
  if (toolResults === 2)
    return {
      tool: "AskUserQuestion",
      input: {
        questions: [
          {
            question: QUESTION,
            header: "Fix",
            multiSelect: false,
            options: [
              { label: PICK, description: "Match CI to your machine" },
              { label: "Pin Node 20", description: "Match your machine to CI" },
            ],
          },
        ],
      },
    }
  if (toolResults === 3) return { tool: "Bash", input: { command: "touch ci-fix.txt", description: "Write the fix" } }
  return { text: FINAL }
}

const strip = (page: Page) => page.locator(".status-row")

export const busyTurn = async (page: Page, shots: string, chat: boolean) => {
  fs.mkdirSync(shots, { recursive: true })
  const look = chat ? "chat" : "cards"
  await askClaude(page, BUSY_ASK)
  await expect(page.getByText(QUESTION).first()).toBeVisible({ timeout: 240_000 })
  if (chat) await expect(strip(page).locator(".progress-line.waiting")).toBeVisible()
  const field = page.getByRole("textbox", { name: "Claude" })
  await field.fill(STEER)
  await page.keyboard.press("Enter")
  await expect(page.getByText(STEER).first()).toBeVisible()
  console.log(
    `BODY ${look}: ${(await page.locator(".chat-body, .entry-body").first().innerText()).replaceAll("\n", " | ")}`,
  )
  await page.screenshot({ path: path.join(shots, `busy-${look}-question.png`), scale: "css" })
  await page.getByText(PICK).first().click()
  await page.locator("button.kit-button", { hasText: /^Answer/ }).click()
  const allow = (chat ? strip(page) : page).getByRole("button", { name: /^(Yes|Allow|Allow once)$/ }).first()
  await allow.waitFor({ timeout: 240_000 })
  await page.screenshot({ path: path.join(shots, `busy-${look}-approval.png`), scale: "css" })
  await allow.click()
  await expect(page.getByText(FINAL)).toBeVisible({ timeout: 240_000 })
  if (chat) {
    await expect(page.locator(".chat-body .tool-title", { hasText: HELPER })).toHaveCount(1)
    await expect(strip(page).locator(".progress-line.done")).toBeVisible({ timeout: 60_000 })
    await expect(page.locator(".block-header")).toHaveCount(0)
  } else {
    await expect(page.locator(".chat-turn")).toHaveCount(0)
  }
  await page.screenshot({ path: path.join(shots, `busy-${look}-done.png`), scale: "css" })
}

export const manyTurns = async (page: Page, shots: string) => {
  fs.mkdirSync(shots, { recursive: true })
  const turns = page.locator(".chat-turn")
  for (const [at, said] of ["one", "two", "three", "four", "five", "six"].entries()) {
    await askClaude(page, said)
    await expect(turns).toHaveCount(at + 1, { timeout: 240_000 })
    await expect(strip(page).locator(".progress-line.done")).toBeVisible({ timeout: 240_000 })
  }
  const first = turns.first()
  await expect(first.locator(".chat-fold")).toHaveText("Show reply")
  await expect(first.locator(".chat-body")).toHaveCount(0)
  await expect(turns.last().locator(".chat-body")).toBeVisible()
  await expect(turns.last().locator(".chat-ending")).toHaveText(/^\d+(\.\d)? ?(ms|s)$|^\d+m \d+s$/)
  await page.screenshot({ path: path.join(shots, "chat-folded.png"), scale: "css" })
  await first.scrollIntoViewIfNeeded()
  await page.screenshot({ path: path.join(shots, "chat-folded-old.png"), scale: "css" })
  await first.locator(".chat-fold").click()
  await expect(first.locator(".chat-body")).toBeVisible()
}
