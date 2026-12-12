import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, type Locator, type Page } from "@playwright/test"
import { shotsTo } from "./layerOrder.ts"
import { focusedPanel, type Profile, REPO } from "./mozaic.ts"
import { showSketch } from "./tools.ts"

const TITLE = "Emphasis page"

const action = (label: string, more: object = {}) => ({ label, request: "mozaic:sketch/noop", payload: {}, ...more })

const BLOCKS = [
  { headline: { title: TITLE } },
  { primary: action("Merge") },
  { action: action("Later") },
  { action: action("Skip", { emphasis: "quiet" }) },
  { action: action("Delete", { emphasis: "danger" }) },
  { action: action("Add a folder", { icon: "add" }) },
  { action: action("Undo", { hint: "Puts the file back as it was" }) },
  {
    ask: {
      label: "Reword…",
      emphasis: "quiet",
      asked: { request: "mozaic:sketch/noop", payload: {}, field: "comment", placeholder: "What?" },
    },
  },
  {
    menu: {
      text: "Open the menu",
      menu: [
        { label: "Find", does: { copy: "find" }, shortcut: "⌘F" },
        { label: "Copy", does: { copy: "copy" } },
      ],
    },
  },
  { caption: "Taken on Tuesday" },
]

const background = (target: Locator) => target.evaluate((element) => getComputedStyle(element).backgroundColor)
const textColor = (target: Locator) => target.evaluate((element) => getComputedStyle(element).color)

export const emphasis = async (page: Page, you: Profile, shots?: string) => {
  const shot = shotsTo(page, shots)
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "mz-emph-"))
  const file = path.join(folder, "emphasis.sketch.json")
  fs.writeFileSync(file, JSON.stringify({ sketch: 1, title: TITLE, terminal: REPO, blocks: BLOCKS }))
  try {
    await showSketch(page, you, file)
    const panel = page.locator("section[data-panel]").filter({ hasText: "Taken on Tuesday" }).first()
    await expect(panel).toBeVisible()
    const button = (name: string) => panel.getByRole("button", { name, exact: true })
    await expect(button("Merge")).toHaveClass(/\bprimary\b/)
    await expect(button("Later")).toHaveClass(/\bsecondary\b/)
    await expect(button("Skip")).toHaveClass(/\bquiet\b/)
    await expect(button("Delete")).toHaveClass(/\bdanger\b/)
    expect(await background(button("Delete"))).not.toBe(await background(button("Later")))
    expect(await textColor(button("Delete"))).not.toBe(await textColor(button("Skip")))
    await expect(button("Undo")).toHaveAttribute("data-tip", "Puts the file back as it was")
    await expect(button("Reword…")).toHaveClass(/\bquiet\b/)
    await expect(button("Add a folder").locator(".kit-button-icon svg[data-icon=add]")).toBeVisible()
    await expect(panel.locator("p.kit-caption")).toHaveText("Taken on Tuesday")
    await shot("emphasis")
    await focusedPanel(page, panel)
    await panel.getByRole("button", { name: /Open the menu/ }).click()
    const item = (name: string) => page.locator('[role="menu"] [role^="menuitem"]').filter({ hasText: name })
    await expect(item("Find").locator("kbd.kit-menu-shortcut")).toHaveText("⌘F")
    await expect(item("Copy").locator("kbd")).toHaveCount(0)
    await shot("emphasis-menu")
    await page.keyboard.press("Escape")
  } finally {
    fs.rmSync(file, { force: true })
    fs.rmdirSync(folder)
  }
}

export default (page: Page, you: Profile) => emphasis(page, you, process.env.EMPHASIS_SHOTS)
