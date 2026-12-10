import { expect, type Page } from "@playwright/test"
import { shotsTo } from "./layerOrder.ts"

export const tooltips = async (page: Page, shots?: string) => {
  const shot = shotsTo(page, shots)
  const zoomIn = page.getByRole("button", { name: "Zoom in", exact: true })
  const tooltip = page.getByRole("tooltip")
  await expect(zoomIn).toBeVisible()
  await expect(zoomIn).not.toHaveAttribute("title")
  await zoomIn.hover()
  await expect(tooltip).toHaveText("Zoom in")
  await shot("tooltip-zoom-in")
  await page.getByRole("button", { name: "Fit all panels", exact: true }).hover()
  await expect(tooltip).toHaveText("Fit all panels")
  await page.keyboard.press("Escape")
  await expect(tooltip).toHaveCount(0)
  await page.mouse.move(4, 400)
  await expect(tooltip).toHaveCount(0)
}

export default (page: Page) => tooltips(page, process.env.TOOLTIP_SHOTS)
