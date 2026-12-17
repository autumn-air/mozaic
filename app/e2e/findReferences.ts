import fs from "node:fs"
import path from "node:path"
import { expect, type Locator, type Page } from "@playwright/test"
import { openFile, openingPanels, problemsShown, project, wordCenter } from "./languageServers.ts"
import { focusedPanel, menuCommand, type Profile } from "./mozaic.ts"
import { tool } from "./tools.ts"

type Found = { readonly word: string; readonly total: number; readonly places: readonly { readonly line: number }[] }

const referencesPanels = (page: Page) => page.locator('section[data-panel][aria-label*="References"]')

const placeAt = async (page: Page, panel: Locator, row: string, word: string) => {
  await page.getByRole("button", { name: "Fit all panels" }).click()
  await panel.click({ position: { x: 10, y: 10 } })
  const line = panel.locator(".cm-line", { hasText: row })
  const at = await wordCenter(line, word)
  await page.mouse.click(at.x, at.y)
  return at
}

const rowsOf = (found: Locator) =>
  found
    .locator(".code-place")
    .evaluateAll((rows) =>
      rows.map(
        (row) => `${row.querySelector(".code-place-line")?.textContent} ${row.querySelector("mark")?.textContent}`,
      ),
    )

export const findReferences = async (page: Page, you: Profile, shots?: string) => {
  const made = project(you)
  try {
    const panel = await openFile(page, you, made.file)
    await problemsShown(panel)

    openingPanels(you, { references: "peek" })
    await placeAt(page, panel, "use lib.fake shout", "shout")
    await page.keyboard.press("Shift+F12")
    const peek = page.getByRole("dialog", { name: /References · shout/ })
    await expect(peek).toBeVisible()
    const library = page.locator('section[data-panel]:not([role="dialog"])[aria-label*="lib.fake"]')
    await expect(library).toHaveCount(0)
    await peek.getByRole("button", { name: /^lib\.fake line 3/ }).click()
    await expect(library).toHaveCount(1)
    await expect(library.locator(".cm-activeLine")).toContainText("define shout")
    await expect(peek).toHaveCount(0)
    openingPanels(you, { references: "replace" })

    const at = await placeAt(page, panel, "use greet", "greet")
    await page.mouse.click(at.x, at.y, { button: "right" })
    await page.getByRole("menuitem", { name: "Find references" }).click()
    const found = referencesPanels(page)
    await expect(found).toHaveCount(1)
    await expect(found).toHaveAttribute("aria-label", /References · greet/)
    await expect(found.getByText("References to greet")).toBeVisible()
    await expect(found.getByText("2 in 1 file")).toBeVisible()
    expect(await rowsOf(found)).toEqual(["1 greet", "3 greet"])
    if (shots) {
      fs.mkdirSync(shots, { recursive: true })
      await page.screenshot({ path: path.join(shots, "references.png") })
    }

    await placeAt(page, panel, "use lib.fake shout", "shout")
    await page.keyboard.press("Shift+F12")
    await expect(found).toHaveAttribute("aria-label", /References · shout/)
    await expect(referencesPanels(page)).toHaveCount(1)
    await expect(found.getByText("2 in 2 files")).toBeVisible()
    await expect(found.getByRole("region", { name: "lib.fake" })).toBeVisible()
    await focusedPanel(page, found)
    await found.getByRole("button", { name: /^lib\.fake line 3/ }).click()
    await expect(library).toHaveCount(1)
    await expect(library.locator(".cm-activeLine")).toContainText("define shout")

    await placeAt(page, panel, "define greet", "greet")
    await menuCommand(page, "find-anything")
    await page.keyboard.type("Find references")
    await page.getByRole("option", { name: /^Find references/ }).click()
    await expect(found).toHaveAttribute("aria-label", /References · greet/)
    await expect(referencesPanels(page)).toHaveCount(1)

    const told = JSON.parse(
      await tool(you, "reads", "language_servers_references", { path: made.file, line: 6, column: 15 }),
    ) as Found
    expect(told.word).toBe("shout")
    expect(told.total).toBe(2)
    expect(told.places.map(({ line }) => line)).toEqual([6, 3])
  } finally {
    for (const left of [made.file, made.log, made.wrapper, made.missing, made.library]) fs.rmSync(left, { force: true })
    fs.rmdirSync(made.folder)
  }
}

export default (page: Page, you: Profile) => findReferences(page, you, process.env.FIND_REFERENCES_SHOTS)
