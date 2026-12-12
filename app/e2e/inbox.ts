import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, type Locator, type Page } from "@playwright/test"
import { focusedPanel, type Profile, REPO } from "./mozaic.ts"
import { tool } from "./tools.ts"

const TITLE = "Inbox target"

const sketchFile = () => {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "mz-inbox-"))
  const file = path.join(folder, "target.sketch.json")
  fs.writeFileSync(file, JSON.stringify({ sketch: 1, title: TITLE, terminal: REPO, blocks: [{ heading: "Hello" }] }))
  return { folder, file }
}

const inbox = (page: Page) => page.getByRole("button", { name: /^Inbox/ })

export const openedInbox = async (page: Page) => {
  const listing = page.getByRole("dialog", { name: "Inbox" })
  if (!(await listing.isVisible())) await inbox(page).click()
  return listing
}

const raise = (you: Profile, args: object) => tool(you, "acts", "attention_raise", args)

const WINDOW = "mozaic:window"

const opening = (request: string, payload: object) => [
  { label: "Open", strm: WINDOW, request, payload: JSON.stringify(payload) },
]

export const inboxRows = async (page: Page, you: Profile, shots?: string) => {
  const { folder, file } = sketchFile()
  const shot = async (name: string) => {
    if (!shots) return
    fs.mkdirSync(shots, { recursive: true })
    await page.screenshot({ path: path.join(shots, `${name}.png`) })
  }
  try {
    const terminal = await page.locator("section[data-panel]").first().getAttribute("data-panel")
    if (!terminal) throw new Error("the window has no panel")
    await tool(you, "acts", "sketch_show", { path: file, terminal })
    const sketch = page.locator("section[data-panel]").filter({ hasText: TITLE }).first()
    await expect(sketch).toBeVisible()
    const sketchId = await sketch.getAttribute("data-panel")
    if (!sketchId) throw new Error("the sketch has no panel")

    await raise(you, {
      key: "panel",
      severity: "bad",
      title: "make failed in the sketch",
      panel: sketchId,
      actions: [],
    })
    await raise(you, {
      key: "gone",
      severity: "bad",
      title: "A panel that is closed",
      panel: "terminal:closed",
      actions: [],
    })
    await raise(you, {
      key: "tune",
      severity: "info",
      title: "3 tune-ups from today's review",
      actions: opening("mozaic:window/show-app", { app: "mozaic:tune/tune-ups" }),
    })
    await raise(you, {
      key: "usage",
      severity: "info",
      title: "Claude usage is at 80%",
      actions: opening("mozaic:window/show-app", { app: "mozaic:agent/usage" }),
    })

    let listing: Locator = await openedInbox(page)
    await expect(listing.getByRole("button", { name: "make failed in the sketch" })).toBeVisible({ timeout: 30_000 })
    await shot("rows")

    await page.keyboard.press("Escape")
    await focusedPanel(page, terminal)
    await page.locator(`[data-panel="${terminal}"]`).click()
    listing = await openedInbox(page)
    await listing.getByRole("button", { name: "make failed in the sketch" }).click()
    await expect(sketch.locator(".tp-shield")).toHaveCount(0)

    listing = await openedInbox(page)
    await listing.getByRole("button", { name: "A panel that is closed" }).click()
    await expect(listing.getByRole("button", { name: "A panel that is closed" })).toBeVisible()

    await listing.getByRole("button", { name: "3 tune-ups from today's review" }).click()
    await expect(page.getByRole("region", { name: "Tune-ups" })).toBeVisible()

    listing = await openedInbox(page)
    await listing.getByRole("button", { name: "Claude usage is at 80%" }).click()
    await expect(page.getByRole("dialog", { name: "Claude usage" })).toBeVisible()
    await shot("opened")
  } catch (error) {
    await shot("failed")
    throw error
  } finally {
    fs.rmSync(folder, { recursive: true, force: true })
  }
}
