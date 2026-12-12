import { expect, type Page } from "@playwright/test"
import { settled } from "./mozaic.ts"

const near = (found: number, wanted: number) => Math.abs(found - wanted) < 2

export const dotsFollowAPan = async (page: Page) => {
  const canvas = page.locator(".canvas")
  const position = () => canvas.evaluate((element) => getComputedStyle(element).backgroundPosition)
  const before = await position()
  const view = await canvas.boundingBox()
  if (!view) throw new Error("the canvas isn't on screen")
  await page.mouse.move(view.x + view.width - 60, view.y + view.height - 60)
  await page.mouse.down()
  await page.mouse.move(view.x + view.width - 100, view.y + view.height - 90, { steps: 4 })
  await page.mouse.up()
  await expect.poll(position).not.toBe(before)
}

export const pageFillsItsPanelZoomedOut = async (page: Page) => {
  const zoomOut = page.getByRole("button", { name: "Zoom out" })
  for (let step = 0; step < 6; step += 1) await zoomOut.click()
  const slot = page.locator(".web-frame").first()
  const shown = page.locator(".web-layer > .web-view").first()
  await settled(slot)
  await expect(async () => {
    const [frame, view] = await Promise.all([slot.boundingBox(), shown.boundingBox()])
    if (!frame || !view) throw new Error("the page isn't on screen")
    expect(near(view.x, frame.x)).toBe(true)
    expect(near(view.y, frame.y)).toBe(true)
    expect(near(view.width, frame.width)).toBe(true)
    expect(near(view.height, frame.height)).toBe(true)
  }).toPass()
}
