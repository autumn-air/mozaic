import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { type ElectronApplication, expect, type Locator, type Page } from "@playwright/test"
import { focusedPanel, type Profile, REPO } from "./mozaic.ts"
import { showSketch } from "./tools.ts"

const typed = async (page: Page, line: string) => {
  await page.getByRole("textbox", { name: "Terminal input" }).click()
  await page.keyboard.type(line)
  await page.keyboard.press("Enter")
}

export const copiedAsContext = async (page: Page, app: ElectronApplication, words: Locator, clicks = 2) => {
  await app.evaluate(({ clipboard }) => clipboard.writeText(""))
  if (clicks === 2) await words.dblclick()
  else await words.click({ clickCount: clicks })
  await words.click({ button: "right" })
  await page.getByRole("menuitem", { name: "Agent" }).click()
  await page.getByRole("menuitem", { name: /Copy as context/ }).click()
  await expect.poll(() => app.evaluate(({ clipboard }) => clipboard.readText()), { timeout: 30_000 }).not.toBe("")
  return app.evaluate(({ clipboard }) => clipboard.readText())
}

export const selectedTextNamesItsSource = async (page: Page, app: ElectronApplication, you: Profile) => {
  const folder = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), "mz-source-")))
  const file = path.join(folder, "paths.rs")
  fs.writeFileSync(file, "fn a() {}\nfn resolve_path() {}\n")
  await typed(page, `cd '${REPO}'`)
  await typed(page, `echo terminal_words`)
  const block = page.locator("article.block").filter({ hasText: "terminal_words" }).last()
  await expect(block).toBeVisible({ timeout: 60_000 })
  expect(await copiedAsContext(page, app, block.getByText("terminal_words").last())).toBe(
    "From the output of `echo terminal_words`:\n```\nterminal_words\n```",
  )

  await typed(page, `mozaic open '${file}'`)
  const editor = page.locator("section[data-panel]").filter({ has: page.locator(".cm-editor") })
  await expect(editor).toBeVisible({ timeout: 30_000 })
  const filePanel = await focusedPanel(page, editor)
  const copied = await copiedAsContext(
    page,
    app,
    filePanel.locator(".cm-line", { hasText: "fn resolve_path" }).getByText("resolve_path"),
  )
  expect(copied).toBe(`From \`${file}\`, line 2:\n\`\`\`\nresolve_path\n\`\`\``)

  const blocks = [
    { heading: "1. Which card" },
    { markdown: "Pick the sketch_words card." },
    { options: { state: "card", label: "Which card", options: [{ value: "a", label: "Card a", pros: [], cons: [] }] } },
  ]
  const sketch = path.join(folder, "source.sketch.json")
  fs.writeFileSync(sketch, JSON.stringify({ sketch: 1, title: "Source words", terminal: REPO, blocks }))
  await showSketch(page, you, sketch)
  const sketchPanel = await focusedPanel(
    page,
    page.locator("section[data-panel]").filter({ hasText: "Source words" }).first(),
  )
  const sketched = await copiedAsContext(page, app, sketchPanel.getByText("Pick the sketch_words card."), 3)
  expect(sketched.replace(/\n+```$/, "\n```")).toBe(
    "From “Source words · 1. Which card”:\n```\nPick the sketch_words card.\n```",
  )

  fs.rmSync(folder, { recursive: true, force: true })
}
