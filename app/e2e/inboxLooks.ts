import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, type Page } from "@playwright/test"
import { type Profile, REPO } from "./mozaic.ts"
import { tool } from "./tools.ts"

const noop = (label: string, emphasis?: string) => ({
  label,
  request: "mozaic:sketch/noop",
  payload: "{}",
  ...(emphasis ? { emphasis } : {}),
})

const row = (label: string, tone: string, detail: string, more: object = {}) => ({
  row: { label, tone, detail },
  actions: [noop("Dismiss", "quiet")],
  ...more,
})

const approval = (title: string, more: object = {}) =>
  row(title, "warn", "Main · Claude · 9:31 PM", {
    actions: [noop("Allow once", "primary"), noop("Allow always"), noop("Reject", "quiet"), noop("Dismiss", "quiet")],
    ...more,
  })

const LONG =
  "Claude needs your approval: dotnet test Acme.Finance.Tests --filter FullyQualifiedName~CheckTotalPipe --no-build"

const looks: Record<string, object[]> = {
  "tone-edge": [
    approval("Claude needs your approval: npm test", { edge: "warn", open: noop("Open") }),
    row("acme up failed after 48s (exit 1)", "bad", "Main · Terminal · 9:02 PM", { edge: "bad", open: noop("Open") }),
  ],
  "tone-dot": [
    approval("Claude needs your approval: npm test"),
    row("acme up failed after 48s (exit 1)", "bad", "Main · Terminal · 9:02 PM"),
  ],
  "closed-reopen": [
    row("Graph shapes · 2 of 5 answered", "warn", "Main · Sketch · 9:20 PM", { edge: "warn", open: noop("Open") }),
    row("Claude answered your thread on “skip voided lines”", "info", "Main · Thread · 9:40 PM", {
      edge: "info",
      open: noop("Open"),
    }),
  ],
  "closed-says": [
    row("acme up failed after 48s (exit 1)", "bad", "Main · Terminal · closed · 9:02 PM", { edge: "bad" }),
    row("Graph shapes · 2 of 5 answered", "warn", "Main · Sketch · closed · 9:20 PM", { edge: "warn" }),
  ],
  "closed-moves": [
    row("acme up failed after 48s (exit 1)", "info", "Main · Terminal, closed · 9:02 PM", { edge: "info" }),
    row("Graph shapes · 2 of 5 answered", "info", "Main · Sketch, closed · 9:20 PM", { edge: "info" }),
  ],
  "long-title": [approval(LONG, { edge: "warn", open: noop("Open") })],
}

export const inboxLooks = async (page: Page, you: Profile, shots: string) => {
  fs.mkdirSync(shots, { recursive: true })
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "mz-looks-"))
  try {
    const terminal = await page.locator("section[data-panel]").first().getAttribute("data-panel")
    const names = Object.keys(looks)
    const blocks = names.flatMap((name) => [
      { heading: name },
      { listing: { entries: looks[name], grouping: "as-given", "fold-in-front": false } },
    ])
    const file = path.join(folder, "looks.sketch.json")
    fs.writeFileSync(file, JSON.stringify({ sketch: 1, title: "looks", terminal: REPO, blocks }))
    await tool(you, "acts", "sketch_show", { path: file, terminal })
    const panel = page.locator("section[data-panel]").filter({ hasText: "tone-edge" }).first()
    await expect(panel).toBeVisible()
    await page.getByRole("button", { name: "Fit all panels" }).click()
    const listings = panel.locator(".listing")
    await expect(listings).toHaveCount(names.length)
    for (const [at, name] of names.entries()) {
      const listing = listings.nth(at)
      await listing.scrollIntoViewIfNeeded()
      await listing.screenshot({ path: path.join(shots, `${name}.png`) })
    }
    const answer = (label: string) => ({ label, strm: "mozaic:sketch", request: "mozaic:sketch/noop", payload: "{}" })
    await tool(you, "acts", "attention_raise", {
      key: "approval",
      severity: "warn",
      title: LONG,
      panel: terminal,
      actions: [answer("Allow once"), answer("Allow always"), answer("Reject")],
    })
    await tool(you, "acts", "attention_raise", {
      key: "failed",
      severity: "bad",
      title: "acme up failed after 48s (exit 1)",
      panel: terminal,
      actions: [],
    })
    await tool(you, "acts", "attention_raise", {
      key: "note",
      severity: "info",
      title: "3 tune-ups from today's review",
      actions: [],
    })
    await page.getByRole("button", { name: /^Inbox/ }).click()
    const dialog = page.getByRole("dialog", { name: "Inbox" })
    await expect(dialog.getByRole("button", { name: "Allow once" })).toBeVisible({ timeout: 30_000 })
    await dialog.screenshot({ path: path.join(shots, "real-inbox.png") })
  } finally {
    fs.rmSync(folder, { recursive: true, force: true })
  }
}
