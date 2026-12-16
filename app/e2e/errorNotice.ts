import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, type Page } from "@playwright/test"
import { openedInbox } from "./inbox.ts"
import { focusedPanel, type Profile, REPO } from "./mozaic.ts"
import { tool } from "./tools.ts"

const LATER = "Opens later"

const sketches = () => {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "mz-error-"))
  const later = path.join(folder, "later.sketch.json")
  const source = path.join(folder, "source.sketch.json")
  const action = (label: string) => ({
    label,
    request: "mozaic:sketch/show",
    strm: "mozaic:sketch",
    payload: JSON.stringify({ path: later }),
  })
  fs.writeFileSync(
    source,
    JSON.stringify({
      sketch: 1,
      title: "Error source",
      terminal: REPO,
      blocks: [
        { heading: "Open the other sketch" },
        { primary: action("Show later") },
        { caption: "Below the button" },
      ],
    }),
  )
  const laterSketch = () =>
    fs.writeFileSync(later, JSON.stringify({ sketch: 1, title: LATER, terminal: REPO, blocks: [{ heading: "Hello" }] }))
  return { folder, source, laterSketch }
}

export const errorNotice = async (page: Page, you: Profile, shots?: string) => {
  const { folder, source, laterSketch } = sketches()
  const shot = async (name: string) => {
    if (!shots) return
    fs.mkdirSync(shots, { recursive: true })
    await page.screenshot({ path: path.join(shots, `${name}.png`), scale: "css" })
  }
  try {
    const terminal = await page.locator("section[data-panel]").first().getAttribute("data-panel")
    if (!terminal) throw new Error("the window has no panel")
    await tool(you, "acts", "sketch_show", { path: source, terminal })
    const sketch = page.locator("section[data-panel]").filter({ hasText: "Error source" }).first()
    await expect(sketch.getByRole("button", { name: "Show later" })).toBeVisible({ timeout: 30_000 })

    await focusedPanel(page, sketch)
    await sketch.getByRole("button", { name: "Show later" }).click()
    const notice = sketch.getByRole("alert")
    await expect(notice).toBeVisible()
    await expect(notice.locator(".kit-error-line")).toHaveText(/didn't work|Couldn't|couldn't/)
    await expect(sketch.locator("button:has-text('Show later') + .kit-error")).toBeVisible()
    const raw = notice.locator(".kit-error-details")
    await expect(raw).toBeHidden()
    await notice.getByText("Details", { exact: true }).click()
    await expect(raw).toBeVisible()
    await shot("notice-in-sketch")

    await page
      .context()
      .grantPermissions(["clipboard-read", "clipboard-write"])
      .catch(() => undefined)
    await notice.getByRole("button", { name: "Copy", exact: true }).click()
    await expect(notice.getByRole("button", { name: "Copied" })).toBeVisible()
    const copied = await page.evaluate(() => navigator.clipboard.readText())
    expect(copied).toContain((await notice.locator(".kit-error-line").textContent()) ?? "")
    expect(copied).toContain((await raw.textContent()) ?? "")

    let listing = await openedInbox(page)
    const line = ((await notice.locator(".kit-error-line").textContent()) ?? "").trim()
    await expect(
      listing.getByRole("button", { name: new RegExp(line.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")) }).first(),
    ).toBeVisible({
      timeout: 30_000,
    })
    await shot("notice-in-inbox")
    await page.keyboard.press("Escape")

    laterSketch()
    await notice.getByRole("button", { name: "Try again" }).click()
    await expect(sketch.getByRole("alert")).toHaveCount(0)
    await expect(page.locator("section[data-panel]").filter({ hasText: LATER }).first()).toBeVisible({
      timeout: 30_000,
    })
    listing = await openedInbox(page)
    await expect(
      listing.getByRole("button", { name: new RegExp(line.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")) }),
    ).toHaveCount(0)
    await page.keyboard.press("Escape")
  } finally {
    fs.rmSync(folder, { recursive: true, force: true })
  }
}

const BUILT = path.resolve(import.meta.dirname, "../..", process.env.MOZAIC_BUILT ?? "target/e2e")

export const failedUnfold = async (page: Page, you: Profile, shots?: string) => {
  fs.cpSync(path.join(BUILT, "fixtures/extensions/unfold"), path.join(you.config, "extensions/unfold"), {
    recursive: true,
  })
  await page
    .getByRole("navigation", { name: "Left rail" })
    .getByRole("button", { name: "Today list", exact: true })
    .click()
  const left = page.getByRole("complementary", { name: "Left sidebar" })
  await left.getByRole("button", { name: "Review the notes", exact: true }).click()
  const notice = left.getByRole("alert")
  await expect(notice.locator(".kit-error-line")).toHaveText("No detail for this row yet")
  await expect(notice).toHaveClass(/compact/)
  await expect(notice.getByRole("button", { name: "Try again" })).toBeVisible()
  await expect(notice.getByRole("button", { name: "Copy" })).toBeHidden()
  await notice.getByText("More", { exact: true }).click()
  await expect(notice.getByRole("button", { name: "Copy" })).toBeVisible()
  if (!shots) return
  fs.mkdirSync(shots, { recursive: true })
  await page.screenshot({ path: path.join(shots, "notice-in-row.png"), scale: "css" })
}

const TITLE = "Row that fails"

export const failedRowAction = async (page: Page, you: Profile, shots?: string) => {
  const { folder, laterSketch, later } = rowSketch()
  try {
    await tool(you, "acts", "attention_raise", {
      key: "failing-row",
      severity: "bad",
      title: TITLE,
      actions: [
        {
          label: "Show later",
          strm: "mozaic:sketch",
          request: "mozaic:sketch/show",
          payload: JSON.stringify({ path: later }),
        },
      ],
    })
    const listing = await openedInbox(page)
    const button = listing.getByRole("button", { name: `Show later: ${TITLE}`, exact: true })
    await expect(button).toBeVisible({ timeout: 30_000 })
    await button.click()
    const notice = listing.getByRole("alert").filter({ hasText: "Couldn't find that file or folder" })
    await expect(notice).toBeVisible()
    const above = notice.locator("xpath=preceding-sibling::*[1]")
    await expect(above).toContainText(TITLE)
    await expect(notice.getByRole("button", { name: "Try again" })).toBeVisible()
    if (shots) {
      fs.mkdirSync(shots, { recursive: true })
      await page.screenshot({ path: path.join(shots, "notice-under-row.png"), scale: "css" })
    }
    laterSketch()
    await notice.getByRole("button", { name: "Try again" }).click()
    await expect(listing.getByRole("alert")).toHaveCount(0)
  } finally {
    fs.rmSync(folder, { recursive: true, force: true })
  }
}

const rowSketch = () => {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "mz-error-row-"))
  const later = path.join(folder, "later.sketch.json")
  const laterSketch = () =>
    fs.writeFileSync(later, JSON.stringify({ sketch: 1, title: LATER, terminal: REPO, blocks: [{ heading: "Hello" }] }))
  return { folder, later, laterSketch }
}
