import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, type Locator, type Page } from "@playwright/test"
import { focusedPanel, openPalette, type Profile, REPO } from "./mozaic.ts"
import { tool } from "./tools.ts"

const NAME = "Port chips · Prototype"
const RAIL = "Ports · Prototype"

const shotOf = (shots?: string) => async (target: Locator, name: string) => {
  if (!shots) return
  fs.mkdirSync(shots, { recursive: true })
  await target.screenshot({ path: path.join(shots, `${name}.png`) })
}

const prototype = () => ({
  sketch: 1,
  kind: "extension-prototype",
  title: "Port chips",
  icon: "server",
  terminal: REPO,
  places: [
    {
      in: "panel",
      blocks: [
        { section: { title: "Ports", count: "2 listening", folds: 0 } },
        { text: "web on 4201" },
        { text: "api on 4300" },
      ],
    },
    { in: "rail", title: "Ports", blocks: [{ text: "web is listening" }] },
    { in: "inbox", title: "web stopped listening", detail: "4201 · terminal 1", severity: "warn" },
    { in: "palette", entries: [{ label: "Show ports", detail: "opens the Ports panel" }] },
  ],
})

export const extensionPrototype = async (page: Page, you: Profile, ending: "Build it" | "Drop it", shots?: string) => {
  const shot = shotOf(shots)
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "mz-ext-prototype-"))
  const file = path.join(folder, "port-chips.sketch.json")
  try {
    fs.writeFileSync(file, JSON.stringify(prototype()))
    const terminal = await page.locator("section[data-panel]").first().getAttribute("data-panel")
    if (!terminal) throw new Error("the window has no panel")
    await tool(you, "acts", "sketch_show", { path: file, terminal })

    const panel = page.locator("section[data-panel]").filter({ hasText: NAME }).first()
    await expect(panel.getByText("web on 4201")).toBeVisible({ timeout: 30_000 })
    await expect(panel.getByText("Prototype · stand-in data")).toBeVisible()
    await expect(panel.getByText(/^Live$/)).toBeVisible()
    await focusedPanel(page, panel)
    await page.getByRole("button", { name: "Fit all panels" }).click()
    await shot(panel, "panel")

    const rail = page.getByRole("button", { name: RAIL, exact: true })
    await expect(rail).toBeVisible({ timeout: 30_000 })
    await expect(rail.locator('svg[data-icon="server"]')).toBeVisible()
    await expect(page.getByText("web is listening")).toBeVisible({ timeout: 30_000 })
    await expect(page.getByText("Prototype · stand-in data").first()).toBeVisible()
    await shot(page.locator(".docked-body").first(), "rail")

    const bar = page.locator(".docked-body").getByRole("button", { name: ending })
    await expect(panel.getByRole("button", { name: "Build it" })).toBeVisible()
    await expect(panel.getByRole("button", { name: "Drop it" })).toBeVisible()
    await expect(page.locator(".docked-body").getByRole("button", { name: "Build it" })).toBeVisible()
    const palette = page.getByRole("dialog", { name: "Command palette" })
    const typed = await openPalette(page)
    await typed.fill("Show ports")
    const entry = palette.getByRole("option", { name: /^Show ports Prototype · opens the Ports panel/ })
    await expect(entry).toBeVisible({ timeout: 30_000 })
    await shot(palette, "palette")
    await page.keyboard.press("Escape")
    await page.getByRole("button", { name: /^Inbox/ }).click()
    const inbox = page.getByRole("dialog", { name: "Inbox" })
    await expect(inbox.getByText("web stopped listening")).toBeVisible({ timeout: 30_000 })
    await expect(inbox.getByRole("button", { name: "Build it" })).toHaveCount(0)
    await shot(inbox, "inbox")
    await page.keyboard.press("Escape")

    await bar.click()
    await expect(page.locator("section[data-panel]").filter({ hasText: NAME })).toHaveCount(0, { timeout: 30_000 })
    await expect(page.getByRole("button", { name: RAIL, exact: true })).toHaveCount(0, { timeout: 30_000 })
    await expect(page.getByText("web stopped listening")).toHaveCount(0, { timeout: 30_000 })
    await (await openPalette(page)).fill("Show ports")
    await expect(palette).toBeVisible()
    await expect(entry).toHaveCount(0)
    await page.keyboard.press("Escape")
    return file
  } finally {
    fs.rmSync(folder, { recursive: true, force: true })
  }
}
