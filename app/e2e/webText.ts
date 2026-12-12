import { expect, type Page } from "@playwright/test"
import { focusedPanel } from "./mozaic.ts"

const menu = (page: Page, command: string) => page.evaluate((menu) => postMessage({ menu }, "*"), command)

const pageRatio = (page: Page) =>
  page.evaluate(() =>
    (
      document.querySelector("webview") as unknown as { executeJavaScript: (code: string) => Promise<number> }
    ).executeJavaScript("window.devicePixelRatio"),
  )

const windowRatio = (page: Page) => page.evaluate(() => window.devicePixelRatio)

export const textSizeZoomsThePageOnly = async (page: Page) => {
  const web = page.locator("section[data-panel]").filter({ has: page.locator(".web-frame") })
  await focusedPanel(page, web)
  await expect.poll(() => pageRatio(page), { timeout: 60_000 }).toBeGreaterThan(0)
  const [pageBefore, windowBefore] = [await pageRatio(page), await windowRatio(page)]
  await menu(page, "zoom-in")
  await expect.poll(() => pageRatio(page)).toBeCloseTo(pageBefore * 1.1, 1)
  expect(await windowRatio(page)).toBe(windowBefore)
  await menu(page, "zoom-reset")
  await expect.poll(() => pageRatio(page)).toBeCloseTo(pageBefore, 1)
}
