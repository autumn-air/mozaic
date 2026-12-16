import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, type Page } from "@playwright/test"
import { focusedPanel, type Profile, REPO, settled } from "./mozaic.ts"
import { showSketch } from "./tools.ts"

const cards = (prefix: string) =>
  [0, 1, 2].map((at) => ({ key: `${prefix}${at}`, title: `${prefix} card ${at}`, kind: `Story ${at}` }))

const sketchFile = (folder: string) => {
  const file = path.join(folder, "drag.sketch.json")
  const board = {
    label: "Work",
    move: "move-card",
    columns: [
      { key: "todo", title: "To do", cards: cards("todo") },
      { key: "done", title: "Done", cards: cards("done") },
    ],
  }
  fs.writeFileSync(file, JSON.stringify({ sketch: 1, title: "Drag", terminal: REPO, blocks: [{ board }] }))
  return file
}

const near = (found: number, wanted: number) => Math.abs(found - wanted) <= 4

export const aDraggedCardStaysUnderThePointer = async (page: Page, you: Profile, shots?: string) => {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "mz-board-drag-"))
  try {
    await showSketch(page, you, sketchFile(folder))
    await expect(page.locator(".kit-board")).toHaveCount(1)
    await focusedPanel(page, page.locator("[data-panel]", { has: page.locator(".kit-board") }))
    await page.getByRole("button", { name: "Fit all panels" }).click()
    const card = page.locator(".board-card", { hasText: "todo card 0" })
    const zoomOut = page.getByRole("button", { name: "Zoom out" })
    const scaleNow = () => card.evaluate((each: HTMLElement) => each.getBoundingClientRect().width / each.offsetWidth)
    await settled(card)
    for (let step = 0; step < 4 && (await scaleNow()) > 0.8; step += 1) {
      await zoomOut.click()
      await settled(card)
    }
    await settled(card)
    const scale = await card.evaluate((each: HTMLElement) => each.getBoundingClientRect().width / each.offsetWidth)
    expect(scale).toBeLessThan(0.95)
    const box = await card.boundingBox()
    if (!box) throw new Error("the card isn't on screen")
    const grab = { x: 20, y: 12 }
    const start = { x: box.x + grab.x, y: box.y + grab.y }
    const target = page.locator(".board-column", { hasText: "Done" }).locator(".board-cards")
    const into = await target.boundingBox()
    if (!into) throw new Error("the target column isn't on screen")
    const end = { x: into.x + into.width / 2, y: into.y + into.height - 6 }
    const lifted = page.locator(".board-card[data-lifted]")
    const underPointer = async (at: { x: number; y: number }) => {
      const now = await lifted.boundingBox()
      if (!now) throw new Error("the lifted card isn't on screen")
      expect(near(at.x - now.x, grab.x)).toBe(true)
      expect(near(at.y - now.y, grab.y)).toBe(true)
    }
    await page.mouse.move(start.x, start.y)
    await page.mouse.down()
    const along = (part: number) => ({ x: start.x + (end.x - start.x) * part, y: start.y + (end.y - start.y) * part })
    await page.mouse.move(along(0.4).x, along(0.4).y, { steps: 6 })
    await expect(lifted).toHaveCount(1)
    await underPointer(along(0.4))
    if (shots) {
      fs.mkdirSync(shots, { recursive: true })
      await page.screenshot({ path: path.join(shots, "mid-drag.png") })
    }
    await page.mouse.move(along(1).x, along(1).y, { steps: 6 })
    await underPointer(along(1))
    await expect(target).toHaveAttribute("data-end", "")
    await page.mouse.up()
    await expect(lifted).toHaveCount(0)
  } finally {
    fs.rmSync(path.join(folder, "drag.sketch.json"), { force: true })
    fs.rmdirSync(folder)
  }
}

export default (page: Page, you: Profile) => aDraggedCardStaysUnderThePointer(page, you, "/tmp/mozaic-shots-board-drag")
