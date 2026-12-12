import fs from "node:fs"
import { expect, type Page } from "@playwright/test"
import type { Profile } from "./mozaic.ts"
import { tool } from "./tools.ts"

const pictureWidth = (file: string) => fs.readFileSync(file).readUInt32BE(16)

const seen = async (you: Profile, panel: string, width: number) => {
  const file = await tool(you, "reads", "sketch_see_panel", { panel, width })
  expect(fs.existsSync(file)).toBe(true)
  return file
}

export const seePanelPicturesAny = async (page: Page, you: Profile) => {
  const frame = page.locator("section.tp[data-panel]").first()
  await expect(frame).toBeVisible()
  const panel = await frame.getAttribute("data-panel")
  if (panel === null) throw new Error("no panel")
  const box = await frame.boundingBox()
  const before = box ? `${box.x},${box.y},${box.width},${box.height}` : ""
  expect(pictureWidth(await seen(you, panel, 420))).toBeGreaterThanOrEqual(420)
  const app = await seen(you, "app:mozaic:catalog/extensions", 320)
  expect(pictureWidth(app)).toBeGreaterThanOrEqual(320)
  const after = await frame.boundingBox()
  expect(after ? `${after.x},${after.y},${after.width},${after.height}` : "").toBe(before)
}
