import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, type Page } from "@playwright/test"
import { focusedPanel, type Profile, REPO } from "./mozaic.ts"
import { showSketch } from "./tools.ts"

const TITLE = "Pick again page"

const option = (value: string) => ({ value, label: value, description: `Fix it in ${value}` })

const BLOCKS = [
  {
    form: {
      fields: [
        {
          name: "picked",
          label: "Where should the fix go?",
          input: { picks: { options: [option("Pipe"), option("Service")], many: false } },
          value: "[]",
        },
      ],
      buttons: [{ label: "Answer", request: "mozaic:sketch/noop", payload: {}, emphasis: "primary" }],
    },
  },
  { caption: TITLE },
]

export const pickAgain = async (page: Page, you: Profile) => {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "mz-pa-"))
  const file = path.join(folder, "pick-again.sketch.json")
  fs.writeFileSync(file, JSON.stringify({ sketch: 1, title: TITLE, terminal: REPO, blocks: BLOCKS }))
  try {
    await showSketch(page, you, file)
    const card = page.locator("section[data-panel]").filter({ hasText: TITLE }).first()
    const panel = await focusedPanel(page, card)
    const pipe = panel.getByRole("radio", { name: /Pipe/ })
    const service = panel.getByRole("radio", { name: /Service/ })
    await pipe.click()
    await expect(pipe).toBeChecked()
    await pipe.click()
    await expect(pipe).not.toBeChecked()
    await service.click()
    await pipe.click()
    await expect(pipe).toBeChecked()
    await expect(service).not.toBeChecked()
    await pipe.focus()
    await page.keyboard.press("Space")
    await expect(pipe).not.toBeChecked()
    await expect(service).not.toBeChecked()
  } finally {
    fs.rmSync(file, { force: true })
  }
}
