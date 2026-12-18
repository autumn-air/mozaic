import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, type Locator, type Page, test } from "@playwright/test"
import { fakeClaude, focusedPanel, inWindow, profile, removed } from "./mozaic.ts"
import { showSketch } from "./tools.ts"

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

const smaller = async (page: Page, panel: Locator, by: { x: number; y: number }) => {
  const frame = await panel.boundingBox()
  if (!frame) throw new Error("the panel isn't on screen")
  await page.mouse.move(frame.x + frame.width - 2, frame.y + frame.height - 2)
  await page.mouse.down()
  await page.mouse.move(frame.x + frame.width - 2 - by.x, frame.y + frame.height - 2 - by.y, { steps: 8 })
  await page.mouse.up()
}

const inside = async (inner: Locator, outer: Locator) => {
  const [box, frame] = [await inner.boundingBox(), await outer.boundingBox()]
  if (!box || !frame) return false
  return box.x >= frame.x - 1 && box.x + box.width <= frame.x + frame.width + 1
}

const startedOn = async (page: Page, words: Locator, comment: string) => {
  await words.dblclick()
  await words.click({ button: "right" })
  await page.getByRole("menuitem", { name: "Agent" }).click()
  await page.getByRole("menuitem", { name: /Start a thread/ }).click()
  await page.getByRole("textbox", { name: /Start a thread/ }).fill(comment)
  await page.getByRole("button", { name: /^Comment/ }).click()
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
      await expect(thread.getByText("↳ in Claude's turn")).toHaveCount(1, { timeout: 60_000 })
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

test("Threads look: in a narrow and short reading panel the thread opens inline and stays inside the panel", async () => {
  const folder = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), "mz-threads-")))
  const file = path.join(folder, "notes.md")
  fs.writeFileSync(
    file,
    "# Notes\n\nThe plan reads the turn's files before the folder.\n\nThen it writes the answer.\n",
  )
  const you = profile("threads-look-read")
  try {
    await inWindow(you, async (page) => {
      const reading = await opened(page, file, (on) =>
        on.locator("section[data-panel]").filter({ has: on.locator(".editor-read") }),
      )
      await startedOn(page, reading.getByText("turn's files"), "Is that right?")
      await smaller(page, reading, { x: 120, y: 60 })
      const count = reading.getByRole("button", { name: /Open thread/ })
      await count.click()
      const thread = reading.getByRole("region", { name: "Thread", exact: true })
      await expect(thread).toContainText("Is that right?")
      await expect.poll(() => inside(thread, reading)).toBe(true)
      await expect(reading.getByText("Then it writes the answer.")).toBeVisible()
      await zoomedOver(page, reading, 1)
      await shot(reading, "new-overflow-2-reading-narrow")
    })
  } finally {
    removed(you)
    fs.rmSync(folder, { recursive: true, force: true })
  }
})

test("Threads look: in a narrow and short file panel the thread opens inline and stays inside the panel", async () => {
  const folder = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), "mz-threads-")))
  const file = path.join(folder, "paths.rs")
  fs.writeFileSync(file, "fn a() {}\nfn resolve_path() {}\nlet x = resolve_path();\n")
  const you = profile("threads-look-file")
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
      await smaller(page, editor, { x: 220, y: 80 })
      await editor.locator(".gutter-thread").click()
      const thread = editor.getByRole("region", { name: "Thread", exact: true })
      await expect(thread).toContainText("Why this order?")
      await expect.poll(() => inside(thread, editor)).toBe(true)
      await zoomedOver(page, editor, 1)
      await shot(editor, "new-overflow-5-file-narrow-short")
    })
  } finally {
    removed(you)
    fs.rmSync(folder, { recursive: true, force: true })
  }
})

test("Threads look: a thread on a command's output opens under the output, inside its block", async () => {
  const you = profile("threads-look-out")
  try {
    await inWindow(you, async (page) => {
      const input = page.getByRole("textbox", { name: "Terminal input" })
      await input.click()
      await page.keyboard.type("echo reading the turn files")
      await page.keyboard.press("Enter")
      const output = page.locator("article.block", { hasText: "reading the turn files" }).first()
      await expect(output).toBeVisible({ timeout: 30_000 })
      await startedOn(page, output.locator(".entry-body").getByText("reading the turn files").first(), "Why echo?")
      await page.getByRole("button", { name: /Open thread/ }).click()
      const thread = page.getByRole("region", { name: "Thread", exact: true })
      await expect(thread).toContainText("Why echo?")
      await expect(output.getByRole("region", { name: "Thread", exact: true })).toHaveCount(1)
      const [top, bottom] = [await output.locator(".entry-body").boundingBox(), await thread.boundingBox()]
      if (top && bottom && SHOTS)
        await page.screenshot({
          path: `${SHOTS}/new-command-output-thread.png`,
          clip: { x: top.x, y: top.y, width: top.width, height: bottom.y + bottom.height - top.y + 8 },
        })
    })
  } finally {
    removed(you)
  }
})

test("Threads look: a thread on a sketch's words opens under them, inside the sketch", async () => {
  const folder = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), "mz-threads-")))
  const file = path.join(folder, "plan.sketch.json")
  const blocks = [
    { heading: "Two ways" },
    { markdown: "**Option A** reads the folder first, then the turn's files." },
    { markdown: "**Option B** reads the turn's files first, then the folder." },
    { text: "Pick one." },
  ]
  fs.writeFileSync(file, JSON.stringify({ sketch: 1, title: "Two ways", blocks }))
  const you = profile("threads-look-sketch")
  try {
    await inWindow(you, async (page) => {
      await showSketch(page, you, file)
      const sketch = page.locator("section[data-panel]").filter({ hasText: "Two ways" }).first()
      await expect(sketch).toBeVisible({ timeout: 30_000 })
      await page.getByRole("button", { name: "Fit all panels" }).click()
      const panel = await focusedPanel(page, sketch)
      await startedOn(page, panel.getByText("turn's files first"), "Is B the better order?")
      await panel.getByRole("button", { name: /Open thread/ }).click()
      const thread = panel.getByRole("region", { name: "Thread", exact: true })
      await expect(thread).toContainText("Is B the better order?")
      await expect(panel.getByText("Pick one.")).toBeVisible()
      await expect.poll(() => inside(thread, panel)).toBe(true)
      await zoomedOver(page, panel, 1)
      await shot(panel, "new-sketch-thread")
    })
  } finally {
    removed(you)
    fs.rmSync(folder, { recursive: true, force: true })
  }
})

test("Threads look: the title bar counts a panel's threads and lists them, and the rail's Threads lists the workspace's", async () => {
  const folder = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), "mz-threads-")))
  const file = path.join(folder, "paths.rs")
  fs.writeFileSync(file, "fn a() {}\nfn resolve_path() {}\nlet x = resolve_path();\nfn other_name() {}\n")
  const claude = await fakeClaude(({ prompt }) => ({
    text: prompt.includes("Why this order?") ? "Because the turn's files come first." : "ok",
  }))
  const you = profile("threads-look-find", { api: claude.url })
  try {
    await inWindow(you, async (page) => {
      const editor = await opened(page, file, (on) =>
        on.locator("section[data-panel]").filter({ has: on.locator(".cm-editor") }),
      )
      await startedOn(
        page,
        editor.locator(".cm-line", { hasText: "fn other_name" }).getByText("other_name"),
        "Is this name right?",
      )
      await expect(page.locator(".thread-chip")).toContainText("answered", { timeout: 120_000 })
      await startedOn(
        page,
        editor.locator(".cm-line", { hasText: "fn resolve_path" }).getByText("resolve_path"),
        "Why this order?",
      )
      await expect(page.getByRole("button", { name: /^Threads · 2 open/ })).toBeVisible({ timeout: 120_000 })
      fs.writeFileSync(file, "fn a() {}\nfn resolve_path() {}\nlet x = resolve_path();\nfn renamed() {}\n")
      await expect(editor.locator(".cm-content")).toContainText("renamed", { timeout: 30_000 })
      await editor.getByRole("button", { name: /^Threads · / }).click()
      const list = page.getByRole("dialog", { name: "Threads in this panel" })
      await expect(list).toContainText("lost its place")
      await expect(list).toContainText("other_name")
      await shot(list, "new-panel-threads-list")
      await list.getByRole("button", { name: /other_name/ }).click()
      const thread = editor.getByRole("region", { name: "Thread", exact: true })
      await expect(thread).toContainText("Is this name right?")
      await expect(list).toHaveCount(0)

      await page.getByRole("button", { name: /^Threads(, \d+)?$/ }).click()
      const app = page.locator(".thread-app")
      await expect(app.getByRole("button")).toHaveCount(2)
      await shot(app, "new-workspace-threads")
      await app.getByRole("button", { name: /resolve_path/ }).click()
      await expect(editor.getByRole("region", { name: "Thread", exact: true })).toContainText("Why this order?")
    })
  } finally {
    await claude.close()
    removed(you)
    fs.rmSync(folder, { recursive: true, force: true })
  }
})

test("Threads look: a thread on a sketch stays on its block when the words change, and is lost only when the block goes", async () => {
  const folder = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), "mz-threads-")))
  const file = path.join(folder, "plan.sketch.json")
  const sketch = (blocks: readonly object[]) =>
    fs.writeFileSync(file, JSON.stringify({ sketch: 1, title: "Two ways", blocks }))
  const heading = { heading: "Two ways" }
  const optionA = { markdown: "**Option A** reads the folder first, then the turn's files." }
  const optionB = { markdown: "**Option B** reads the turn's files first, then the folder." }
  const pick = { text: "Pick one." }
  sketch([heading, optionA, optionB, pick])
  const you = profile("threads-look-anchor")
  try {
    await inWindow(you, async (page) => {
      await showSketch(page, you, file)
      const sketchPanel = page.locator("section[data-panel]").filter({ hasText: "Two ways" }).first()
      await expect(sketchPanel).toBeVisible({ timeout: 30_000 })
      await page.getByRole("button", { name: "Fit all panels" }).click()
      const panel = await focusedPanel(page, sketchPanel)
      await startedOn(page, panel.getByText("files first, then the folder"), "Is B the better order?")
      const count = panel.getByRole("button", { name: /Open thread/ })
      await expect(count).toBeVisible()
      const thread = panel.getByRole("region", { name: "Thread", exact: true })
      const sits = async () => {
        const [at, block] = [await count.boundingBox(), await panel.getByText("Option B").boundingBox()]
        return !!at && !!block && Math.abs(at.y - block.y) < 30
      }
      await expect.poll(sits).toBe(true)

      sketch([heading, optionA, { markdown: "**Option B** starts from the files, and reads the folder last." }, pick])
      await expect(panel.getByText("starts from the files")).toBeVisible({ timeout: 30_000 })
      await expect(count).toBeVisible()
      await count.click()
      await expect(thread).toContainText("The words this thread was on have changed")
      await expect(thread).toContainText("Is B the better order?")
      await zoomedOver(page, panel, 1)
      await shot(panel, "new-sketch-anchor-4-block-reworded")
      await count.click()

      sketch([
        { markdown: "A new note above." },
        heading,
        optionA,
        { markdown: "**Option B** starts from the files, and reads the folder last." },
        pick,
      ])
      await expect(panel.getByText("A new note above.")).toBeVisible({ timeout: 30_000 })
      await expect.poll(sits).toBe(true)

      sketch([heading, optionA, pick])
      await expect(panel.getByText("starts from the files")).toHaveCount(0, { timeout: 30_000 })
      await panel.getByRole("button", { name: /^Threads · / }).click()
      await expect(page.getByRole("dialog", { name: "Threads in this panel" })).toContainText("lost its place")
    })
  } finally {
    removed(you)
    fs.rmSync(folder, { recursive: true, force: true })
  }
})

test("Threads look: the box to start a thread stays inside the canvas, Comment button and all, near the window's right edge", async () => {
  const folder = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), "mz-threads-")))
  const file = path.join(folder, "wide.rs")
  fs.writeFileSync(file, `fn a() {}\nlet value = ${"x".repeat(6)} + the_last_words_on_this_long_line_end_here;\n`)
  const you = profile("threads-look-edge")
  try {
    await inWindow(you, async (page) => {
      const editor = await opened(page, file, (on) =>
        on.locator("section[data-panel]").filter({ has: on.locator(".cm-editor") }),
      )
      const words = editor
        .locator(".cm-line", { hasText: "the_last_words" })
        .getByText("the_last_words_on_this_long_line_end_here")
      await words.dblclick()
      await words.click({ button: "right" })
      await page.getByRole("menuitem", { name: "Agent" }).click()
      await page.getByRole("menuitem", { name: /Start a thread/ }).click()
      const card = page.getByRole("dialog", { name: /Start a thread/ })
      await card.getByRole("textbox").fill("Is this the end?")
      const comment = card.getByRole("button", { name: /^Comment/ })
      await card
        .locator(".ask-target button")
        .first()
        .evaluate((each) => {
          each.textContent = "Claude in This is a comment in a thread Mozaic keeps with the words it is on"
        })
      const [box, button, area, view] = [
        await card.boundingBox(),
        await comment.boundingBox(),
        await page.locator(".workspace-body").boundingBox(),
        page.viewportSize() ?? (await page.evaluate(() => ({ width: innerWidth, height: innerHeight }))),
      ]
      if (!box || !button || !area) throw new Error("the box isn't on screen")
      expect(button.x + button.width).toBeLessThanOrEqual(box.x + box.width)
      const [target, hint] = [
        await card.locator(".ask-target").boundingBox(),
        await card.locator(".ask-card-foot > .hint").boundingBox(),
      ]
      if (!target || !hint) throw new Error("the box has no foot")
      const apart =
        target.x + target.width <= hint.x + 1 ||
        hint.x + hint.width <= target.x + 1 ||
        target.y + target.height <= hint.y + 1
      expect(apart).toBe(true)
      for (const each of [box, button]) {
        expect(each.x).toBeGreaterThanOrEqual(area.x)
        expect(each.y).toBeGreaterThanOrEqual(area.y)
        expect(each.x + each.width).toBeLessThanOrEqual(Math.min(area.x + area.width, view.width))
        expect(each.y + each.height).toBeLessThanOrEqual(Math.min(area.y + area.height, view.height))
      }
      await shot(card, "new-start-box-right-edge")
      await comment.click()
      await expect(editor.locator(".gutter-thread")).toHaveText("💬1")
    })
  } finally {
    removed(you)
    fs.rmSync(folder, { recursive: true, force: true })
  }
})
