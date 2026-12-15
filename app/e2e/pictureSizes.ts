import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, type Locator, type Page } from "@playwright/test"
import { focusedPanel, type Profile, REPO } from "./mozaic.ts"
import { png } from "./pictures.ts"
import { showSketch } from "./tools.ts"

const LOADS = 90_000

const drawnSize = (picture: Locator) =>
  picture.evaluate((image: HTMLImageElement) => {
    return { width: image.offsetWidth, height: image.offsetHeight }
  })

export const picturesDrawAtTheSizeTheyAppeared = async (page: Page, you: Profile) => {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "mz-sizes-"))
  fs.writeFileSync(path.join(folder, "plain.png"), png(400, 300, 1))
  fs.writeFileSync(path.join(folder, "retina.png"), png(800, 600, 2, 144))
  fs.writeFileSync(path.join(folder, "logo@2x.png"), png(600, 200, 3))
  fs.writeFileSync(path.join(folder, "tall.png"), png(200, 3000, 4))
  const blocks = ["plain", "retina", "logo@2x", "tall"].map((name) => ({ image: { path: `${name}.png`, alt: name } }))
  const file = path.join(folder, "sizes.sketch.json")
  fs.writeFileSync(file, JSON.stringify({ sketch: 1, title: "Picture sizes", terminal: REPO, blocks }))
  await showSketch(page, you, file)
  const sketch = page.locator("section[data-panel]").filter({ hasText: "Picture sizes" }).first()
  const panel = await focusedPanel(page, sketch)
  const picture = (alt: string) => panel.getByRole("img", { name: alt })
  await expect.poll(() => drawnSize(picture("plain")), { timeout: LOADS }).toEqual({ width: 400, height: 300 })
  await expect.poll(() => drawnSize(picture("retina")), { timeout: LOADS }).toEqual({ width: 400, height: 300 })
  await expect.poll(() => drawnSize(picture("logo@2x")), { timeout: LOADS }).toEqual({ width: 300, height: 100 })
  const body = await panel.locator(".tp-body").evaluate((element) => element.clientHeight)
  await expect.poll(async () => (await drawnSize(picture("tall"))).height, { timeout: LOADS }).toBeLessThanOrEqual(body)
  await picture("plain").click()
  await expect(page.getByRole("dialog")).toBeVisible()
  await page.keyboard.press("Escape")
  await expect(page.getByRole("dialog")).toBeHidden()
  await panel.getByRole("button", { name: "Show full size: tall" }).click()
  await expect(page.getByRole("dialog")).toBeVisible()
}
