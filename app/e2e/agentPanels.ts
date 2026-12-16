import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, type Page } from "@playwright/test"
import { shotsTo } from "./layerOrder.ts"
import { focusedPanel, type Profile, REPO } from "./mozaic.ts"
import { tool } from "./tools.ts"

const TITLE = "Agent panel"
const INTRO = "A panel your agent drew."

const panelBlocks = (once: string, always: string) => [
  { markdown: INTRO },
  { action: { label: "Touch once", request: "mozaic:terminal/run", payload: { command: `touch ${once}` } } },
  { action: { label: "Touch always", request: "mozaic:terminal/run", payload: { command: `touch ${always}` } } },
]

const shown = async (page: Page, you: Profile, file: string) => {
  const terminal = await page.locator("section[data-panel]").first().getAttribute("data-panel")
  if (!terminal) throw new Error("the window has no panel")
  await tool(you, "acts", "sketch_show", { path: file, terminal })
  const sketch = page.locator("section[data-panel]").filter({ hasText: INTRO }).first()
  await expect(sketch.getByText(INTRO)).toBeVisible({ timeout: 30_000 })
  return focusedPanel(page, sketch)
}

export const agentPanels = async (page: Page, you: Profile, shots?: string) => {
  const shot = shotsTo(page, shots)
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "mz-agent-panels-"))
  const once = path.join(folder, "once")
  const always = path.join(folder, "always")
  const file = path.join(folder, "agent.sketch.json")
  try {
    fs.writeFileSync(
      file,
      JSON.stringify({
        sketch: 1,
        title: TITLE,
        terminal: fs.realpathSync(you.env.HOME ?? REPO),
        blocks: panelBlocks(once, always),
      }),
    )
    const sketch = await shown(page, you, file)
    await expect(sketch.getByRole("button", { name: "Send my picks" })).toHaveCount(0)
    await expect(sketch.getByText("Live", { exact: true })).toHaveCount(0)
    await expect(sketch.locator(".sk-bar.plain")).toHaveCount(1)
    await shot("plain")

    const card = sketch.getByText(/^This panel wants to run “touch .*”\.$/)
    await sketch.getByRole("button", { name: "Touch once" }).click()
    await expect(card).toBeVisible()
    await expect(page.getByRole("alertdialog")).toHaveCount(0)
    await shot("question")
    await sketch.getByRole("button", { name: "Run once", exact: true }).click()
    await expect.poll(() => fs.existsSync(once), { timeout: 30_000 }).toBe(true)
    await expect(card).toHaveCount(0)

    fs.rmSync(once)
    await sketch.getByRole("button", { name: "Touch once" }).click()
    await expect(card).toBeVisible()
    await sketch.getByRole("button", { name: "Cancel" }).click()
    await expect(card).toHaveCount(0)
    expect(fs.existsSync(once)).toBe(false)
    await sketch.getByRole("button", { name: "Touch once" }).click()
    await expect(card).toBeVisible()
    await sketch.getByRole("button", { name: "Run once", exact: true }).click()
    await expect.poll(() => fs.existsSync(once), { timeout: 30_000 }).toBe(true)

    await sketch.getByRole("button", { name: "Touch always" }).click()
    await expect(card).toBeVisible()
    await sketch.getByRole("button", { name: "Always allow this button" }).click()
    await expect.poll(() => fs.existsSync(always), { timeout: 30_000 }).toBe(true)
    await expect(card).toHaveCount(0)
    fs.rmSync(always)
    await sketch.getByRole("button", { name: "Touch always" }).click()
    await expect.poll(() => fs.existsSync(always), { timeout: 30_000 }).toBe(true)
    await expect(card).toHaveCount(0)
    await shot("allowed")
  } finally {
    fs.rmSync(folder, { recursive: true, force: true })
  }
}
