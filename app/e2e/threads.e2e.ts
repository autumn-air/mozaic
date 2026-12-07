import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, type Locator, type Page, test } from "@playwright/test"
import { fakeClaude, focusedPanel, inWindow, profile, removed } from "./mozaic.ts"

const SHOTS = process.env.THREADS_SHOTS

const shot = async (page: Page, name: string) => {
  if (!SHOTS) return
  fs.mkdirSync(SHOTS, { recursive: true })
  await page.screenshot({ path: `${SHOTS}/${name}.png` })
}

const opened = async (page: Page, file: string, within: (page: Page) => Locator) => {
  const terminal = page
    .locator("section[data-panel]")
    .filter({ has: page.getByRole("textbox", { name: "Terminal input" }) })
  await terminal.getByRole("textbox", { name: "Terminal input" }).click()
  await page.keyboard.type(`mozaic open '${file}'`)
  await page.keyboard.press("Enter")
  const panel = within(page)
  await expect(panel).toBeVisible({ timeout: 30_000 })
  await page.getByRole("button", { name: "Fit all panels" }).click()
  return focusedPanel(page, panel)
}

const startedOn = async (page: Page, words: Locator, comment: string) => {
  await words.dblclick()
  await words.click({ button: "right" })
  await page.getByRole("menuitem", { name: "Agent" }).click()
  await page.getByRole("menuitem", { name: /Start a thread/ }).click()
  await page.getByRole("textbox", { name: /Start a thread/ }).fill(comment)
  await page.getByRole("button", { name: /^Comment/ }).click()
}

test("Threads: a thread on a file line is marked in the gutter, answered in place, resolved, and lost when its words go", async () => {
  const folder = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), "mz-threads-")))
  const file = path.join(folder, "paths.rs")
  fs.writeFileSync(file, "fn a() {}\nfn resolve_path() {}\nlet x = resolve_path();\n")
  const you = profile("threads")
  try {
    await inWindow(you, async (page) => {
      const editor = await opened(page, file, (on) =>
        on.locator("section[data-panel]").filter({ has: on.locator(".cm-editor") }),
      )
      await startedOn(
        page,
        editor.locator(".cm-line", { hasText: "fn resolve_path" }).getByText("resolve_path"),
        "Why this order?",
      )
      const mark = editor.locator(".gutter-thread")
      await expect(mark).toHaveText("💬1")
      await expect(editor.locator(".cm-thread")).toHaveText("resolve_path")
      await mark.click()
      const thread = page.getByRole("dialog", { name: "Thread" })
      await expect(thread).toContainText("Why this order?")
      await shot(page, "file-thread-open")
      await thread.getByRole("textbox").fill("Because the turn's files come first")
      await thread.getByRole("button", { name: "Reply" }).click()
      await expect(thread).toContainText("Because the turn's files come first")
      await expect(mark).toHaveText("💬2")
      await thread.getByRole("button", { name: "Resolve" }).click()
      await expect(mark).toHaveCount(0)
      await page.keyboard.press("Escape")
      await page.getByRole("button", { name: /Show resolved/ }).click()
      await expect(mark).toHaveText("💬2")
      await mark.click()
      await page.getByRole("dialog", { name: "Thread" }).getByRole("button", { name: "Reopen" }).click()
      await page.keyboard.press("Escape")
      await expect(page.getByRole("button", { name: /resolved/ })).toHaveCount(0)
      await expect(mark).toHaveText("💬2")

      fs.writeFileSync(file, "fn a() {}\nfn renamed() {}\nlet x = renamed();\n")
      await expect(editor.locator(".cm-content")).toContainText("renamed", { timeout: 30_000 })
      await expect(mark).toHaveCount(0)
      await expect(page.getByRole("region", { name: "Threads" })).toContainText("resolve_path")
      await shot(page, "file-thread-lost")
    })
  } finally {
    removed(you)
    fs.rmSync(folder, { recursive: true, force: true })
  }
})

test("Threads: a thread in the reading view tints its words, counts at the end, and opens in place", async () => {
  const folder = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), "mz-threads-")))
  const file = path.join(folder, "notes.md")
  fs.writeFileSync(file, "# Notes\n\nThe plan reads the turn's files before the folder.\n")
  const you = profile("threads-read")
  try {
    await inWindow(you, async (page) => {
      const reading = await opened(page, file, (on) =>
        on.locator("section[data-panel]").filter({ has: on.locator(".editor-read") }),
      )
      await startedOn(page, reading.getByText("turn's files"), "Is that right?")
      const count = page.getByRole("button", { name: /Open thread/ })
      await expect(count).toContainText("1")
      await count.click()
      await expect(page.getByRole("dialog", { name: "Thread" })).toContainText("Is that right?")
      await expect.poll(() => page.evaluate(() => CSS.highlights.get("thread-open")?.size ?? 0)).toBe(1)
      await shot(page, "reading-thread-open")
    })
  } finally {
    removed(you)
    fs.rmSync(folder, { recursive: true, force: true })
  }
})

test("Threads: the agent answers in the thread, the exchange is signed in its terminal, and the chip says answering then answered until you open it", async () => {
  const folder = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), "mz-threads-")))
  const file = path.join(folder, "paths.rs")
  fs.writeFileSync(file, "fn a() {}\nfn resolve_path() {}\nlet x = resolve_path();\n")
  const claude = await fakeClaude(({ prompt }) => ({
    text: prompt.includes("Why this order?") ? "Because the turn's files come first." : "ok",
  }))
  const you = profile("threads-agent", { api: claude.url })
  try {
    await inWindow(you, async (page) => {
      const editor = await opened(page, file, (on) =>
        on.locator("section[data-panel]").filter({ has: on.locator(".cm-editor") }),
      )
      const words = editor.locator(".cm-line", { hasText: "fn resolve_path" }).getByText("resolve_path")
      await words.dblclick()
      await words.click({ button: "right" })
      await page.getByRole("menuitem", { name: "Agent" }).click()
      await page.getByRole("menuitem", { name: /Start a thread/ }).click()
      const popover = page.getByRole("dialog", { name: /Start a thread/ })
      await expect(popover.getByText(/^Claude in /)).toBeVisible()
      await shot(page, "popover-names-the-agent")
      await popover.getByRole("textbox").fill("Why this order?")
      await popover.getByRole("button", { name: /^Comment/ }).click()

      const chip = page.locator(".thread-chip")
      await expect(chip).toContainText("answered", { timeout: 120_000 })
      await shot(page, "chip-answered")
      const mark = editor.locator(".gutter-thread")
      await expect(mark).toHaveText("💬2")
      await expect(page.getByText(/started a thread on .*paths\.rs:2/).first()).toBeVisible()
      await shot(page, "terminal-exchange")
      await mark.click()
      const thread = page.getByRole("dialog", { name: "Thread" })
      await expect(thread).toContainText("Because the turn's files come first.")
      await expect(thread).toContainText("Claude in ")
      await shot(page, "answered-thread")
      await expect(chip).toHaveCount(0)
    })
  } finally {
    await claude.close()
    removed(you)
    fs.rmSync(folder, { recursive: true, force: true })
  }
})
