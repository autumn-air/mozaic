import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, type Page } from "@playwright/test"
import { focusedPanel, type Profile, REPO } from "./mozaic.ts"
import { png } from "./pictures.ts"
import { showSketch } from "./tools.ts"

export const aCardPicksFromItsPicture = async (page: Page, you: Profile) => {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "mz-card-"))
  fs.writeFileSync(path.join(folder, "one.png"), png(300, 180, 1))
  fs.writeFileSync(path.join(folder, "two.png"), png(300, 180, 2))
  const option = (value: string, picture: string) => ({
    value,
    label: `Card ${value}`,
    says: "How it looks.",
    pros: [],
    cons: [],
    picture: { path: picture, alt: `Picture ${value}` },
  })
  const blocks = [
    { heading: "1. Which card" },
    {
      options: {
        state: "card",
        label: "Which card",
        recommended: "a",
        options: [option("a", "one.png"), option("b", "two.png")],
      },
    },
  ]
  const file = path.join(folder, "card.sketch.json")
  fs.writeFileSync(file, JSON.stringify({ sketch: 1, title: "Card pictures", terminal: REPO, blocks }))
  await page.getByRole("textbox", { name: "Terminal input" }).click()
  await page.keyboard.type(`cd '${REPO}'`)
  await page.keyboard.press("Enter")
  await showSketch(page, you, file)
  const sketch = page.locator("section[data-panel]").filter({ hasText: "Card pictures" }).first()
  const panel = await focusedPanel(page, sketch)
  const picture = panel.getByRole("img", { name: "Picture b" })
  await expect(picture).toBeVisible({ timeout: 120_000 })
  const second = panel.getByRole("radio", { name: /Card b/ })
  await expect(second).not.toBeChecked()
  await picture.click()
  await expect(second).toBeChecked({ timeout: 60_000 })
  await expect(page.getByRole("dialog")).toHaveCount(0)
  const corner = panel.getByRole("button", { name: "Show full size: Picture a" })
  await corner.focus()
  await expect(corner).toBeFocused()
  await page.keyboard.press("Enter")
  await expect(page.getByRole("dialog")).toBeVisible()
  await expect(second).toBeChecked()
  await page.keyboard.press("Escape")
  await expect(page.getByRole("dialog")).toHaveCount(0)
}
