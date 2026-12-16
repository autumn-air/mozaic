import { expect, type Locator, type Page } from "@playwright/test"
import { menuCommand, settled } from "./mozaic.ts"

const SETTLE_MS = 600

const panels = (page: Page) => page.locator("section[data-panel]")

const ids = (page: Page) => panels(page).evaluateAll((all) => all.map((each) => each.getAttribute("data-panel") ?? ""))

const madeBy = async (page: Page, make: () => Promise<void>) => {
  const before = new Set(await ids(page))
  await make()
  await expect.poll(async () => (await ids(page)).filter((id) => !before.has(id)).length).toBe(1)
  const [made] = (await ids(page)).filter((id) => !before.has(id))
  return page.locator(`section[data-panel="${made}"]`)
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

export const terminalNearView = async (page: Page) => {
  await expect(page.locator(".canvas")).toBeVisible()
  const first = await madeBy(page, () => menuCommand(page, "new-terminal"))
  await settled(first)
  await expect.poll(() => fullyInView(page, first)).toBe(true)

  const view = await surface(page)
  await page.mouse.move(view.x + view.width - 40, view.y + 120)
  for (let step = 0; step < 6; step++) await page.mouse.wheel(500, 350)
  await expect.poll(() => fullyInView(page, first)).toBe(false)
  await page.waitForTimeout(SETTLE_MS)

  const second = await madeBy(page, () => menuCommand(page, "new-terminal"))
  await settled(second)
  await expect.poll(() => fullyInView(page, second)).toBe(true)
  await expect.poll(() => fullyInView(page, first)).toBe(false)
}

export default terminalNearView
