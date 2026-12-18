import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, type Locator, type Page } from "@playwright/test"
import type { Profile } from "./mozaic.ts"
import { showSketch } from "./tools.ts"

const SETTLE_MS = 600

const sketchFile = (folder: string, title: string) => {
  const file = path.join(folder, `${title}.sketch.json`)
  fs.writeFileSync(file, JSON.stringify({ sketch: 1, title, blocks: [{ heading: title }] }))
  return file
}

const surface = async (page: Page) => {
  const found = await page.locator(".canvas").boundingBox()
  if (!found) throw new Error("the canvas isn't on screen")
  return found
}

const fullyInView = async (page: Page, panel: Locator) => {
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

const shownSketch = async (page: Page, you: Profile, folder: string, title: string) => {
  await showSketch(page, you, sketchFile(folder, title))
  const sketch = page.locator("section[data-panel]").filter({ hasText: title }).first()
  await expect(sketch).toBeVisible({ timeout: 30_000 })
  return sketch
}

export const panelNearOrigin = async (page: Page, you: Profile, shots?: string) => {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "mz-near-origin-"))
  const shoot = async (name: string) => {
    if (!shots) return
    fs.mkdirSync(shots, { recursive: true })
    await page.screenshot({ path: path.join(shots, `${name}.png`) })
  }
  try {
    await expect(page.locator(".canvas")).toBeVisible()
    const terminal = page.locator("section[data-panel]").first()
    await expect(terminal).toBeVisible()

    for (let step = 0; step < 3; step++) await page.getByRole("button", { name: "Zoom out", exact: true }).click()
    await page.waitForTimeout(SETTLE_MS)

    const first = await shownSketch(page, you, folder, "Near one")
    await expect.poll(() => fullyInView(page, first)).toBe(true)
    const terminalBox = await terminal.boundingBox()
    const firstBox = await first.boundingBox()
    if (!terminalBox || !firstBox) throw new Error("a panel has no box")
    const gap = Math.max(
      firstBox.x - (terminalBox.x + terminalBox.width),
      firstBox.y - (terminalBox.y + terminalBox.height),
    )
    expect(gap).toBeLessThan(120)
    await shoot("beside-terminal")

    const view = await surface(page)
    await page.mouse.move(view.x + view.width - 40, view.y + 120)
    for (let step = 0; step < 6; step++) await page.mouse.wheel(500, 350)
    await expect.poll(() => fullyInView(page, terminal)).toBe(false)
    await page.waitForTimeout(SETTLE_MS)

    const second = await shownSketch(page, you, folder, "Near two")
    await expect.poll(() => fullyInView(page, second)).toBe(true)
    await shoot("terminal-out-of-view")
  } finally {
    fs.rmSync(folder, { recursive: true, force: true })
  }
}

export default panelNearOrigin
