import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, type Page } from "@playwright/test"
import { focusedPanel, type Profile } from "./mozaic.ts"
import { showSketch } from "./tools.ts"

export const NOTE = "Look at why the build fails"
export const ANSWER = "Looking at the build now."
const TITLE = "Build trouble"
const LABEL = "Ask Claude to…"

const rectOf = async (panel: ReturnType<Page["locator"]>) => {
  const box = await panel.boundingBox()
  if (!box) throw new Error("the panel has no box")
  return box
}

export const claudeTerminal = async (page: Page, you: Profile, shots: string) => {
  fs.mkdirSync(shots, { recursive: true })
  const empty = fs.mkdtempSync(path.join(os.tmpdir(), "mz-ct-"))
  const file = path.join(empty, "build.sketch.json")
  const ask = {
    label: LABEL,
    terminal: empty,
    asked: { request: "mozaic:agent/prompt", payload: {}, field: "text", placeholder: "fix it" },
  }
  fs.writeFileSync(
    file,
    JSON.stringify({ sketch: 1, title: TITLE, blocks: [{ markdown: "The build fails." }, { ask }] }),
  )
  try {
    await showSketch(page, you, file)
    const panels = page.locator("section[data-panel]")
    const card = panels.filter({ hasText: TITLE }).first()
    await expect(card).toBeVisible()
    const before = await panels.count()
    const sketch = await focusedPanel(page, card)
    await sketch.getByRole("button", { name: LABEL }).click()
    const field = sketch.getByPlaceholder("fix it")
    await field.fill(NOTE)
    await field.press("Meta+Enter")
    await expect(panels).toHaveCount(before + 1, { timeout: 120_000 })
    await expect(page.getByText(ANSWER)).toBeVisible({ timeout: 240_000 })
    const [first, second] = [await rectOf(card), await rectOf(panels.nth(before))]
    expect(second.x >= first.x + first.width || second.y >= first.y + first.height).toBe(true)
    await page.screenshot({ path: path.join(shots, "claude-beside.png"), scale: "css" })
  } finally {
    fs.rmSync(file, { force: true })
    fs.rmdirSync(empty)
  }
}
