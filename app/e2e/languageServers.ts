import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, type Locator, type Page } from "@playwright/test"
import { focusedPanel, mozaic, type Profile, REPO } from "./mozaic.ts"
import { tool } from "./tools.ts"

const FAKE = path.join(REPO, "fixtures/language-servers/fake-lsp.mjs")

type Reported = {
  readonly total: number
  readonly problems: readonly { readonly line: number; readonly severity: string }[]
}

export type Project = {
  readonly folder: string
  readonly file: string
  readonly log: string
  readonly wrapper: string
  readonly missing: string
  readonly library: string
}

export const openingPanels = (you: Profile, picks: Record<string, string>) => {
  for (const [kind, how] of Object.entries(picks))
    mozaic(you, ["setting", "mozaic:canvas", `opening-panels.${kind}`, JSON.stringify(how)])
}

export const project = (you: Profile): Project => {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "mz-language-servers-"))
  const log = path.join(folder, "server.log")
  const wrapper = path.join(folder, "fake-lsp")
  fs.writeFileSync(wrapper, `#!/bin/sh\nexec node '${FAKE}' --log '${log}' "$@"\n`, { mode: 0o755 })
  const file = path.join(folder, "sample.fake")
  fs.writeFileSync(file, "define greet\nTODO say hello\nuse greet\nBROKEN line\nTODO again\nuse lib.fake shout\n")
  const library = path.join(folder, "lib.fake")
  fs.writeFileSync(library, "define other\n\ndefine shout\n")
  mozaic(you, [
    "setting",
    "mozaic:language-servers",
    "servers",
    JSON.stringify([`.fake = ${wrapper}`, ".nope = zzz-no-such-language-server --stdio"]),
  ])
  openingPanels(you, { definitions: "beside", references: "replace" })
  const missing = path.join(folder, "other.nope")
  fs.writeFileSync(missing, "nothing serves this file\n")
  return { folder, file, log, wrapper, missing, library }
}

export const openFile = async (page: Page, you: Profile, file: string) => {
  const terminal = await page.locator("section[data-panel]").first().getAttribute("data-panel")
  await tool(you, "acts", "file_open_at", { path: file, line: 1, terminal: terminal?.replace(/^panel:/, "") })
  const panel = page.locator(`section[data-panel][aria-label*="${path.basename(file)}"]`)
  await expect(panel).toBeVisible()
  return focusedPanel(page, panel)
}

export const problemsShown = async (panel: Locator) => {
  const shown = panel.locator('.cm-problem-gutter .cm-gutterElement:not([style*="hidden"])')
  await expect(shown.locator(".cm-problem-bad")).toHaveCount(1)
  await expect(shown.locator(".cm-problem-warn")).toHaveCount(2)
  await expect(panel.locator(".cm-mark.cm-mark-bad")).toHaveCount(1)
  await expect(panel.locator(".editor-problems")).toHaveAccessibleName("1 error, 2 warnings")
  await expect(panel.locator(".editor-problems")).toHaveText("⚠ 2 · ✕ 1")
}

const diagnosticsTool = async (you: Profile, file: string) => {
  const whole = JSON.parse(await tool(you, "reads", "language_servers_diagnostics", {})) as Reported
  expect(whole.total).toBe(3)
  const cut = JSON.parse(
    await tool(you, "reads", "language_servers_diagnostics", { path: file, firstLine: 4, lastLine: 4 }),
  ) as Reported
  expect(cut.problems.map(({ line, severity }) => [line, severity])).toEqual([[4, "error"]])
}

export const wordCenter = (line: Locator, word: string) =>
  line.evaluate((element, wanted) => {
    const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT)
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const at = node.textContent?.indexOf(wanted) ?? -1
      if (at < 0) continue
      const range = document.createRange()
      range.setStart(node, at)
      range.setEnd(node, at + wanted.length)
      const box = range.getBoundingClientRect()
      return { x: box.left + box.width / 2, y: box.top + box.height / 2 }
    }
    throw new Error(`no ${wanted} in the line`)
  }, word)

const libraryPanel = (page: Page) => page.locator('section[data-panel][aria-label*="lib.fake"]')

export const hoverAndDefinition = async (page: Page, panel: Locator, shots?: string) => {
  const line = panel.locator(".cm-line", { hasText: "use lib.fake shout" })
  const at = await wordCenter(line, "shout")
  await page.mouse.move(at.x, at.y)
  const card = page.locator(".cm-tooltip .hover-card")
  await expect(card).toContainText("Docs for shout")
  await expect(card.locator("pre")).toContainText("shout: text")
  if (shots) await page.screenshot({ path: path.join(shots, "hover.png") })
  await page.mouse.move(at.x + 400, at.y + 120)
  await expect(card).toHaveCount(0)
  await page.keyboard.down("Meta")
  await page.mouse.click(at.x, at.y)
  await page.keyboard.up("Meta")
  const opened = libraryPanel(page)
  await expect(opened).toHaveCount(1)
  await expect(opened.locator(".cm-activeLine")).toContainText("define shout")
  await expect
    .poll(async () => {
      const here = await panel.boundingBox()
      const there = await opened.boundingBox()
      return (there?.x ?? 0) >= (here?.x ?? 0) + (here?.width ?? 0) - 1
    })
    .toBe(true)
  if (shots) await page.screenshot({ path: path.join(shots, "definition.png") })
  await page.getByRole("button", { name: "Fit all panels" }).click()
  await panel.click({ position: { x: 10, y: 10 } })
  const again = await wordCenter(line, "shout")
  await page.mouse.click(again.x, again.y)
  await page.keyboard.press("F12")
  await expect(libraryPanel(page)).toHaveCount(1)
  await page.mouse.click(again.x, again.y, { button: "right" })
  await page.getByRole("menuitem", { name: "Go to definition" }).click()
  await expect(libraryPanel(page)).toHaveCount(1)
}

export const languageServers = async (page: Page, you: Profile, shots?: string) => {
  const made = project(you)
  try {
    const panel = await openFile(page, you, made.file)
    await problemsShown(panel)
    await diagnosticsTool(you, made.file)
    const chip = panel.locator(".editor-chip .segment")
    await expect(chip).toContainText("fake-lsp")
    await expect(chip).toContainText("running")
    if (shots) {
      fs.mkdirSync(shots, { recursive: true })
      await page.screenshot({ path: path.join(shots, "problems.png") })
    }
    await hoverAndDefinition(page, panel, shots)
    fs.appendFileSync(made.file, "BROKEN too\n")
    await expect(panel.locator(".editor-problems")).toHaveText("⚠ 2 · ✕ 2")
    await chip.click()
    const standing = page.getByText("Running · stops after 10 idle minutes")
    await expect(standing).toBeVisible()
    const restart = page.getByRole("menuitemradio", { name: "Restart", exact: true })
    expect((await standing.boundingBox())?.y).toBeLessThan((await restart.boundingBox())?.y ?? 0)
    if (shots) await page.screenshot({ path: path.join(shots, "menu.png") })
    await page.getByRole("menuitemradio", { name: "Stop", exact: true }).click()
    await expect(chip).toContainText("stopped")
    await expect(panel.locator(".editor-problems")).toHaveCount(0)
    await chip.click()
    await page.getByRole("menuitemradio", { name: "Start", exact: true }).click()
    await expect(chip).toContainText("running")
    await expect(panel.locator(".editor-problems")).toHaveText("⚠ 2 · ✕ 2")
    expect(fs.readFileSync(made.log, "utf8")).toContain("initialize")
    const missing = await openFile(page, you, made.missing)
    const quiet = missing.locator(".editor-chip .segment")
    await expect(quiet).toContainText("zzz-no-such-language-server")
    await expect(quiet).toContainText("not found")
    await quiet.click()
    await expect(page.getByText(/isn't on your PATH/)).toBeVisible()
    await expect(page.getByRole("menuitemradio", { name: "Check again" })).toBeVisible()
    await expect(page.getByText(/Change the command in Settings/)).toBeVisible()
    if (shots) await page.screenshot({ path: path.join(shots, "not-found.png") })
    await page.keyboard.press("Escape")
  } finally {
    for (const left of [made.file, made.log, made.wrapper, made.missing, made.library]) fs.rmSync(left, { force: true })
    fs.rmdirSync(made.folder)
  }
}

export default (page: Page, you: Profile) => languageServers(page, you, process.env.LANGUAGE_SERVERS_SHOTS)
