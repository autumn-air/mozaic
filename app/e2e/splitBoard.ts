import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, type Locator, type Page } from "@playwright/test"
import { type Profile, REPO } from "./mozaic.ts"
import { showSketch } from "./tools.ts"

const LIST = "Work"
const PICKED = "Draw the board"

const card = (key: string, title: string) => ({ key, title, kind: "Story", color: "blue" })

const board = {
  board: {
    label: LIST,
    compact: true,
    columns: [
      { key: "doing", title: "Doing", cards: [card("draw", PICKED), card("open", "Open a card's page")] },
      { key: "done", title: "Done", cards: [card("ship", "Ship it")] },
    ],
  },
}

const detail = [
  { back: { label: LIST, request: "mozaic:sketch/show", payload: "{}" } },
  { heading: PICKED },
  { text: "The page of the card picked from the board." },
]

const sketchFile = (folder: string, title: string, chosen: boolean) => {
  const file = path.join(folder, `${chosen ? "chosen" : "board"}.sketch.json`)
  const blocks = [board, { split: { chosen } }, ...(chosen ? detail : [])]
  fs.writeFileSync(file, JSON.stringify({ sketch: 1, title, terminal: REPO, blocks }))
  return file
}

const panelFor = (page: Page, title: string) => page.locator("section[data-panel]").filter({ hasText: title }).first()

const widthOf = async (locator: Locator) => (await locator.boundingBox())?.width ?? 0

const laidOutWidth = (locator: Locator) => locator.evaluate((element) => (element as HTMLElement).offsetWidth)

const shot = async (panel: Locator, shots: string | undefined, name: string) => {
  if (!shots) return
  fs.mkdirSync(shots, { recursive: true })
  await panel.screenshot({ path: path.join(shots, `${name}.png`) })
}

const shown = async (page: Page, you: Profile, file: string, title: string) => {
  await showSketch(page, you, file)
  const panel = panelFor(page, title)
  const list = panel.getByRole("region", { name: LIST, exact: true })
  await expect(panel).toBeVisible({ timeout: 60_000 })
  await page.getByRole("button", { name: "Fit all panels" }).click()
  return { panel, list, detail: panel.locator(".split-detail") }
}

export const boardFillsItsSplit = async (page: Page, you: Profile, shots?: string, wide = false) => {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "mz-split-board-"))
  const files = [sketchFile(folder, "Board alone", false), sketchFile(folder, "Board and page", true)]
  try {
    const [alone, chosen] = files as [string, string]
    const unpicked = await shown(page, you, alone, "Board alone")
    await expect(unpicked.list).toBeVisible()
    await expect(unpicked.detail).toBeHidden()
    expect(await widthOf(unpicked.list)).toBeGreaterThan((await widthOf(unpicked.panel)) * 0.8)
    await shot(unpicked.panel, shots, wide ? "alone-wide" : "alone")

    const picked = await shown(page, you, chosen, "Board and page")
    await expect(picked.detail.getByRole("heading", { name: PICKED })).toBeVisible()
    await expect(picked.detail.getByRole("button", { name: LIST })).toBeVisible()
    await shot(picked.panel, shots, wide ? "page-wide" : "page")
    if (wide) {
      await expect(picked.list).toBeVisible()
      expect(await widthOf(picked.list)).toBeGreaterThan((await widthOf(picked.panel)) * 0.4)
      expect(await laidOutWidth(picked.detail)).toBe(400)
    } else await expect(picked.list).toBeHidden()
  } finally {
    for (const file of files) fs.rmSync(file, { force: true })
    fs.rmdirSync(folder)
  }
}

export default (page: Page, you: Profile) => boardFillsItsSplit(page, you, "/tmp/mozaic-shots-split-board")
