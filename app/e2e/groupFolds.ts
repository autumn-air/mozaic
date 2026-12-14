import { expect, type Page } from "@playwright/test"
import { shotsTo } from "./layerOrder.ts"
import { extensionRow, extensionsSidebar } from "./mozaic.ts"

const GROUP = "Panels"

const head = (page: Page) => extensionsSidebar(page).getByRole("button", { name: new RegExp(`^${GROUP}\\s*\\d+$`) })

const openExtensions = async (page: Page) => {
  await page.getByRole("button", { name: "Extensions", exact: true }).click()
  await expect(extensionsSidebar(page)).toBeVisible()
}

export const groupFolds = async (page: Page, shots?: string) => {
  const shot = shotsTo(page, shots)
  await openExtensions(page)
  const extensions = extensionsSidebar(page)
  await expect(head(page)).toHaveAttribute("aria-expanded", "true")
  const terminal = extensionRow(extensions, "terminal")
  await expect(terminal).toBeVisible()

  await terminal.hover()
  await expect(page.getByRole("tooltip")).toHaveText(/\S/)
  await shot("point")
  await page.mouse.move(4, 4)

  await head(page).click()
  await expect(head(page)).toHaveAttribute("aria-expanded", "false")
  await expect(terminal).toHaveCount(0)
  await shot("folded")

  await page.getByRole("button", { name: "Extensions", exact: true }).click()
  await expect(extensions).toBeHidden()
  await openExtensions(page)
  await expect(head(page)).toHaveAttribute("aria-expanded", "false")
  await expect(extensionRow(extensions, "terminal")).toHaveCount(0)

  await extensions.getByRole("searchbox", { name: "Search extensions" }).fill("terminal")
  await expect(extensionRow(extensions, "terminal")).toBeVisible()
  await shot("searching")
  await extensions.getByRole("searchbox", { name: "Search extensions" }).fill("")
  await expect(extensionRow(extensions, "terminal")).toHaveCount(0)
  await expect(head(page)).toHaveAttribute("aria-expanded", "false")

  await head(page).click()
  await expect(extensionRow(extensions, "terminal")).toBeVisible()
}

export default (page: Page) => groupFolds(page, "/tmp/rework-2b")
