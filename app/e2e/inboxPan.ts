import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, type Locator, type Page } from "@playwright/test"
import { type Profile, REPO, settled } from "./mozaic.ts"
import { tool } from "./tools.ts"

const TITLE = "Pan target"
const LINE = "make failed in the pan target"

const prototype = () => ({
  sketch: 1,
  title: TITLE,
  terminal: REPO,
  blocks: [
    { heading: "Layout" },
    { picks: { state: "one", options: [{ value: "a", label: "Alpha", description: "First" }] } },
  ],
})

const sketchPanel = (page: Page) => page.locator("section[data-panel]").filter({ hasText: TITLE }).first()

const surface = async (page: Page) => {
  const found = await page.locator(".canvas").boundingBox()
  if (!found) throw new Error("the canvas isn't on screen")
  return found
}

const inView = async (page: Page, panel: Locator) => {
  const view = await surface(page)
  const found = await panel.boundingBox()
  if (!found) return false
  return (
    found.x >= view.x &&
    found.y >= view.y &&
    found.x + found.width <= view.x + view.width &&
    found.y + found.height <= view.y + view.height
  )
}

const panAway = async (page: Page, panel: Locator) => {
  const view = await surface(page)
  await page.mouse.move(view.x + view.width - 30, view.y + 250)
  for (let step = 0; step < 50; step++) await page.mouse.wheel(40, 40)
  await expect.poll(() => inView(page, panel)).toBe(false)
}

const openLine = async (page: Page) => {
  const listing = page.getByRole("dialog", { name: "Inbox" })
  if (!(await listing.isVisible())) await page.getByRole("button", { name: /^Inbox/ }).click()
  await listing.getByRole("button", { name: LINE, exact: true }).click()
}

export const inboxPan = async (page: Page, you: Profile, shots?: string) => {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "mz-inbox-pan-"))
  const file = path.join(folder, "pan.sketch.json")
  const shot = async (name: string) => {
    if (!shots) return
    fs.mkdirSync(shots, { recursive: true })
    await page.screenshot({ path: path.join(shots, `${name}.png`) })
  }
  try {
    fs.writeFileSync(file, JSON.stringify(prototype()))
    const terminal = await page.locator("section[data-panel]").first().getAttribute("data-panel")
    await tool(you, "acts", "sketch_show", { path: file, terminal })
    const sketch = sketchPanel(page)
    await expect(sketch).toBeVisible()
    const panel = await sketch.getAttribute("data-panel")
    await tool(you, "acts", "attention_raise", { key: "pan", severity: "bad", title: LINE, panel, actions: [] })
    await page.getByRole("button", { name: /^Inbox/ }).click()
    await expect(page.getByRole("dialog", { name: "Inbox" }).getByText(LINE)).toBeVisible({ timeout: 30_000 })
    await page.keyboard.press("Escape")

    await panAway(page, sketch)
    await shot("panned-away")
    await openLine(page)
    await expect.poll(() => inView(page, sketch), { timeout: 15_000 }).toBe(true)
    await settled(sketch)
    await shot("brought-into-view")

    await page.keyboard.press("Escape")
    await panAway(page, sketch)
    await tool(you, "acts", "workspace_create_workspace", { name: "Elsewhere" })
    await page
      .getByRole("button", { name: /Elsewhere/ })
      .first()
      .click()
    await expect(page.locator("section[data-panel]").filter({ hasText: TITLE })).toHaveCount(0)
    await openLine(page)
    await expect(sketchPanel(page)).toBeVisible({ timeout: 30_000 })
    await expect.poll(() => inView(page, sketchPanel(page)), { timeout: 15_000 }).toBe(true)
    await shot("after-a-workspace-switch")
  } catch (error) {
    await shot("failed")
    throw error
  } finally {
    fs.rmSync(folder, { recursive: true, force: true })
  }
}
