import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, type Locator, type Page } from "@playwright/test"
import { shotsTo } from "./layerOrder.ts"
import { type Profile, REPO } from "./mozaic.ts"
import { showSketch } from "./tools.ts"

const TITLE = "Roles page"

const BLOCKS = [
  { headline: { title: TITLE } },
  { heading: "A heading" },
  { section: { title: "Outer section", folds: 2 } },
  { section: { title: "Inner section", folds: 1 } },
  { markdown: "# Markdown one\n\n## Markdown two\n\n### Markdown three\n\nBody words." },
  { facts: { title: "Facts title", facts: [{ label: "Label", value: "Value" }] } },
]

const font = (target: Locator) =>
  target.evaluate((element) => {
    const style = getComputedStyle(element)
    return `${style.fontWeight} ${style.fontSize}`
  })

const drawnAs = async (target: Locator, expected: string) => expect.poll(() => font(target)).toBe(expected)

export const textRoles = async (page: Page, you: Profile, shots?: string) => {
  const shot = shotsTo(page, shots)
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "mz-roles-"))
  const file = path.join(folder, "roles.sketch.json")
  fs.writeFileSync(file, JSON.stringify({ sketch: 1, title: TITLE, terminal: REPO, blocks: BLOCKS }))
  try {
    await showSketch(page, you, file)
    const panel = page.locator("section[data-panel]").filter({ hasText: "Outer section" }).first()
    await expect(panel).toBeVisible()
    const heading = (name: string) => panel.getByRole("heading", { name, exact: true })
    await drawnAs(heading(TITLE), "600 18px")
    await drawnAs(heading("A heading"), "600 15px")
    await drawnAs(heading("Outer section"), "600 15px")
    await drawnAs(heading("Inner section"), "600 13px")
    await drawnAs(heading("Markdown one"), "600 18px")
    await drawnAs(heading("Markdown two"), "600 15px")
    await drawnAs(heading("Markdown three"), "600 13px")
    await drawnAs(panel.getByText("Body words.", { exact: true }), "400 13px")
    await drawnAs(heading("Facts title"), "600 12px")
    await drawnAs(panel.getByText("Value", { exact: true }), "400 13px")
    await shot("text-roles")
  } finally {
    fs.rmSync(file, { force: true })
    fs.rmdirSync(folder)
  }
}

export default (page: Page, you: Profile) => textRoles(page, you, process.env.TEXT_ROLES_SHOTS)
