import { expect, type Locator, type Page } from "@playwright/test"
import { focusedPanel, settled } from "./mozaic.ts"

const middle = async (over: Locator) => {
  await settled(over)
  const box = await over.boundingBox()
  if (!box) throw new Error("there's nothing on screen to point at")
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 }
}

const bottomOf = async (panel: Locator) => {
  await settled(panel)
  const box = await panel.boundingBox()
  if (!box) throw new Error("the panel isn't on screen")
  return box.y + box.height
}

const pullCornerTo = async (page: Page, panel: Locator, gap: number, free: boolean, other: Locator) => {
  const target = (await bottomOf(other)) - gap
  const corner = await middle(panel.getByRole("button", { name: /^Resize / }))
  const by = target - (await bottomOf(panel))
  await page.mouse.move(corner.x, corner.y)
  await page.mouse.down()
  if (free) await page.keyboard.down("Meta")
  await page.mouse.move(corner.x, corner.y + by, { steps: 4 })
  const drawn = await page.locator(".snap-guide").count()
  await page.mouse.up()
  if (free) await page.keyboard.up("Meta")
  return drawn
}

export const resizingSnapsToANeighbor = async (page: Page) => {
  const panels = page.locator("section[data-panel]")
  const web = panels.filter({ has: page.locator(".web-frame") })
  const terminal = panels.filter({ hasNot: page.locator(".web-frame") }).first()
  await focusedPanel(page, terminal)
  const drawn = await pullCornerTo(page, terminal, 5, false, web)
  await settled(terminal)
  expect(Math.abs((await bottomOf(terminal)) - (await bottomOf(web)))).toBeLessThan(1.5)
  expect(drawn).toBeGreaterThan(0)
  const freed = await pullCornerTo(page, terminal, 40, true, web)
  await settled(terminal)
  expect(Math.abs((await bottomOf(web)) - (await bottomOf(terminal)) - 40)).toBeLessThan(2)
  expect(freed).toBe(0)
}
