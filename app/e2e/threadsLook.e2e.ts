import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, type Locator, type Page, test } from "@playwright/test"
import { fakeClaude, focusedPanel, inWindow, profile, removed } from "./mozaic.ts"

const SHOTS = process.env.THREADS_LOOK_SHOTS

const shot = async (over: Locator, name: string) => {
  if (!SHOTS) return
  fs.mkdirSync(SHOTS, { recursive: true })
  await over.screenshot({ path: `${SHOTS}/${name}.png` })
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

const zoomedOver = async (page: Page, panel: Locator, steps = 3) => {
  const box = await panel.boundingBox()
  if (!box) throw new Error("the panel isn't on screen")
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
  await page.keyboard.down("Meta")
  for (let step = 0; step < steps; step++) await page.mouse.wheel(0, -120)
  await page.keyboard.up("Meta")
}

const startedOn = async (page: Page, words: Locator, comment: string) => {
  await words.dblclick()
  await words.click({ button: "right" })
  await page.getByRole("menuitem", { name: "Agent" }).click()
  await page.getByRole("menuitem", { name: /Start a thread/ }).click()
  await page.getByRole("textbox", { name: /Start a thread/ }).fill(comment)
  await page.getByRole("button", { name: /^Comment/ }).dispatchEvent("click")
}

test("Threads look: a file thread is flat, with Claude's replies in colour and a mark on a comment added to its turn", async () => {
  const folder = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), "mz-threads-")))
  const file = path.join(folder, "paths.rs")
  fs.writeFileSync(file, "fn a() {}\nfn resolve_path() {}\nlet x = resolve_path();\n")
  let release = () => {}
  const held = new Promise<void>((resolve) => {
    release = resolve
  })
  const claude = await fakeClaude(async ({ prompt }) => {
    if (prompt.includes("Why this order?")) await held
    return { text: "Because the turn's files come first." }
  })
  const you = profile("threads-look", { api: claude.url })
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
      await mark.click()
      const thread = editor.getByRole("region", { name: "Thread" })
      await expect(page.getByText(/thread on “resolve_path”/).first()).toBeVisible({ timeout: 120_000 })
      await thread.getByRole("textbox").fill("And the second one?")
      await thread.getByRole("button", { name: "Reply" }).click()
      await expect(thread.getByText("Added to Claude's turn")).toHaveCount(1, { timeout: 60_000 })
      await zoomedOver(page, editor, 1)
      await shot(editor, "new-thread-block")
      release()
      await expect(thread).toContainText("Because the turn's files come first.", { timeout: 120_000 })
      await shot(editor, "new-thread-block-answered")
    })
  } finally {
    release()
    await claude.close()
    removed(you)
    fs.rmSync(folder, { recursive: true, force: true })
  }
})
