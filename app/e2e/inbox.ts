import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, type Locator, type Page } from "@playwright/test"
import { focusedPanel, type Profile, REPO } from "./mozaic.ts"
import { tool } from "./tools.ts"

const TITLE = "Inbox target"

const LONG =
  "Claude wants to run: cargo test -p attention-extension --test daemon -- the_inbox_lists_what_waits_on_you_then_what_failed"

const sketchFile = () => {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "mz-inbox-"))
  const file = path.join(folder, "target.sketch.json")
  fs.writeFileSync(file, JSON.stringify({ sketch: 1, title: TITLE, terminal: REPO, blocks: [{ heading: "Hello" }] }))
  return { folder, file }
}

const inbox = (page: Page) => page.getByRole("button", { name: /^Inbox/ })

export const openedInbox = async (page: Page) => {
  const listing = page.getByRole("dialog", { name: "Inbox", exact: true })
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
    const answer = (label: string) => ({
      label,
      strm: WINDOW,
      request: "mozaic:window/show-app",
      payload: JSON.stringify({ app: "mozaic:tune/tune-ups" }),
    })
    await raise(you, {
      key: "approve",
      severity: "warn",
      title: LONG,
      panel: sketchId,
      actions: [answer("Allow once"), answer("Allow always"), answer("Reject")],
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
    await expect(listing.getByRole("button", { name: "make failed in the sketch", exact: true })).toBeVisible({
      timeout: 30_000,
    })
    await expect(listing.getByRole("heading", { name: /^Inbox/ })).toHaveCount(1)
    const title = await listing.getByRole("button", { name: LONG, exact: true }).boundingBox()
    const answers = await Promise.all(
      ["Allow once", "Allow always", "Reject", "Dismiss"].map((label) =>
        listing.getByRole("button", { name: `${label}: ${LONG}`, exact: true }).boundingBox(),
      ),
    )
    if (!title || answers.some((box) => !box)) throw new Error("the approval's title or buttons are missing")
    const lefts = new Set(answers.map((box) => Math.round(box?.x ?? 0)))
    const widths = new Set(answers.map((box) => Math.round(box?.width ?? 0)))
    expect(lefts.size).toBe(1)
    expect(widths.size).toBe(1)
    const tops = answers.map((box) => box?.y ?? 0)
    expect(tops).toEqual([...tops].sort((a, b) => a - b))
    expect(new Set(tops.map(Math.round)).size).toBe(answers.length)
    expect(tops[0] ?? 0).toBeGreaterThan(title.y + title.height - 4)
    expect(title.height).toBeGreaterThan(40)
    await expect(listing.getByRole("checkbox")).toHaveCount(0)
    await listing.getByRole("button", { name: "Select", exact: true }).click()
    const tick = await listing.getByRole("checkbox", { name: `Select ${LONG}`, exact: true }).boundingBox()
    const shown = await listing.getByRole("button", { name: LONG, exact: true }).boundingBox()
    if (!tick || !shown) throw new Error("the approval has no tick box")
    expect(tick.y).toBeGreaterThanOrEqual(shown.y)
    expect(tick.y + tick.height).toBeLessThan(shown.y + 32)
    await listing.getByRole("button", { name: "Done", exact: true }).click()
    await expect(listing.getByRole("checkbox")).toHaveCount(0)
    await listing.getByRole("button", { name: "Select", exact: true }).click()
    await expect(listing.getByRole("checkbox", { name: "Select all", exact: true })).toBeFocused()
    await page.keyboard.press("Escape")
    await expect(listing.getByRole("checkbox")).toHaveCount(0)
    await expect(listing.getByRole("button", { name: "Select", exact: true })).toBeFocused()
    await shot("rows")

    await page.keyboard.press("Escape")
    await page.locator(".row-items .segment").first().click()
    await expect(page.getByRole("menuitem", { name: /^Dismiss/ })).toHaveCount(0)
    await expect(page.getByRole("menuitem", { name: "make failed in the sketch" })).toBeVisible()
    await page.getByRole("menuitem", { name: "Open the Inbox" }).click()
    await expect(page.getByRole("dialog", { name: "Inbox" })).toBeVisible()
    await page.keyboard.press("Escape")
    await focusedPanel(page, terminal)
    await page.locator(`[data-panel="${terminal}"]`).click()
    listing = await openedInbox(page)
    await listing.getByRole("button", { name: "make failed in the sketch", exact: true }).click()
    await expect(sketch.locator(".tp-shield")).toHaveCount(0)

    listing = await openedInbox(page)
    const closed = listing.getByRole("button", { name: "A panel that is closed", exact: true })
    await expect(closed).toContainText(/ · closed$/)
    await closed.click()
    await expect(page.getByRole("menuitem", { name: "Dismiss" })).toBeVisible()
    await page.keyboard.press("Escape")
    listing = await openedInbox(page)
    await expect(closed).toBeVisible()

    await listing.getByRole("button", { name: "3 tune-ups from today's review", exact: true }).click()
    await expect(page.getByRole("region", { name: "Tune-ups", exact: true })).toBeVisible()

    listing = await openedInbox(page)
    await listing.getByRole("button", { name: "Claude usage is at 80%", exact: true }).click()
    await expect(page.getByRole("dialog", { name: "Claude usage", exact: true })).toBeVisible()
    await shot("opened")

    await page.keyboard.press("Escape")
    listing = await openedInbox(page)
    await listing.getByRole("button", { name: "Clear 2 notices" }).click()
    await expect(listing.getByRole("button", { name: "3 tune-ups from today's review", exact: true })).toHaveCount(0)
    await expect(listing.getByRole("button", { name: "Claude usage is at 80%", exact: true })).toHaveCount(0)
    await expect(listing.getByRole("button", { name: "make failed in the sketch", exact: true })).toBeVisible()
    await expect(listing.getByRole("button", { name: /^Clear/ })).toHaveCount(0)
    await shot("cleared")
  } catch (error) {
    await shot("failed")
    throw error
  } finally {
    fs.rmSync(folder, { recursive: true, force: true })
  }
}
