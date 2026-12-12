import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, type Page } from "@playwright/test"
import { focusedPanel, type Profile, REPO } from "./mozaic.ts"
import { showSketch } from "./tools.ts"

const TITLE = "Nobody to send to"

const BLOCKS = [
  {
    empty: {
      title: TITLE,
      icon: "claude",
      detail: "Open a terminal.",
      action: { label: "New terminal", request: "mozaic:terminal/start", payload: "{}", icon: "terminal" },
    },
  },
]

export const newTerminal = async (page: Page, you: Profile) => {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "mz-nt-"))
  const file = path.join(folder, "nobody.sketch.json")
  fs.writeFileSync(file, JSON.stringify({ sketch: 1, title: TITLE, terminal: REPO, blocks: BLOCKS }))
  try {
    await showSketch(page, you, file)
    const panels = page.locator("section[data-panel]")
    const before = await panels.count()
    const card = page.locator("section[data-panel]").filter({ hasText: TITLE }).first()
    await expect(card).toBeVisible()
    await (await focusedPanel(page, card)).getByRole("button", { name: "New terminal", exact: true }).click()
    await expect(panels).toHaveCount(before + 1)
  } finally {
    fs.rmSync(file, { force: true })
  }
}
