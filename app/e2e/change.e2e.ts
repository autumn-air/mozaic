import fs from "node:fs"
import path from "node:path"
import { expect, type Page, test } from "@playwright/test"
import {
  bareUpstream,
  EXTENSIONS,
  extensionRow,
  fakeClaude,
  focusedPanel,
  inWindow,
  openPalette,
  profile,
  removed,
  sdkWithOwn,
} from "./mozaic.ts"

const SHIPPED_LABEL = "Open a web page…"
const CLAUDES_LABEL = "Open a page on the web…"
const SHIPPED_TAB = 'title = "Web pages"'
const NEWER_TAB = 'title = "Web browsing"'
const ASK = "Rename the web panel's menu entry to Open a page on the web"
const MERGE = "git merge shipped"

const relabel = `sed -i '' 's/${SHIPPED_LABEL}/${CLAUDES_LABEL}/' mozaic.toml && git commit -qam 'Name the web panel ${CLAUDES_LABEL}'`

const allow = async (page: Page) => {
  const button = page.getByRole("button", { name: /^(Yes|Allow|Allow once)$/ }).first()
  await button.waitFor({ timeout: 120_000 })
  await focusedPanel(page, page.locator("[data-panel]").filter({ has: button }))
  await button.click()
}

const newPanelEntry = async (page: Page, label: string) => {
  const field = await openPalette(page)
  await field.fill("web")
  const entry = page.getByRole("option", { name: label })
  return { entry, close: () => page.keyboard.press("Escape") }
}

test("Change: customize a built-in, change it with Claude, see it live, merge a shipped update, offer it upstream, and reset it", async () => {
  const claude = await fakeClaude(({ prompt, toolResults }) => {
    if (toolResults > 0) return { text: "Done." }
    if (prompt.includes(MERGE))
      return {
        tool: "Bash",
        input: { command: "git merge shipped --no-edit -q", description: "Merge the shipped web" },
      }
    if (prompt.includes(ASK))
      return { tool: "Bash", input: { command: relabel, description: "Rename the panel's entry" } }
    return { text: "ok" }
  })
  const { sdk, own } = sdkWithOwn("web")
  const upstream = bareUpstream()
  const you = profile("change", { api: claude.url, sdk, upstream: upstream.url })
  const copy = path.join(you.config, "extensions/web")
  const page$ = (page: Page) => page.locator(`[data-panel="${EXTENSIONS}"]`)
  const status = (page: Page) => page$(page).getByRole("region", { name: "Status" })
  try {
    await inWindow(you, async (page) => {
      await test.step("Customize… web", async () => {
        await page.getByRole("button", { name: "Extensions", exact: true }).click()
        const extensions = await focusedPanel(page, EXTENSIONS)
        await extensionRow(extensions, "web").click()
        await extensions.getByRole("button", { name: "Customize…" }).click()
        await expect(status(page).getByText(/^Built in/)).toBeVisible({ timeout: 240_000 })
        await expect(page$(page).getByRole("heading", { name: "web", exact: true })).toBeVisible()
      })

      await test.step("Change it with Claude and see it live", async () => {
        const input = page.getByRole("textbox", { name: "Terminal input" })
        await focusedPanel(page, page.locator("[data-panel]").filter({ has: input }))
        await input.click()
        await page.keyboard.type("@")
        await page.getByRole("textbox", { name: "Claude" }).fill(ASK)
        await page.keyboard.press("Enter")
        await allow(page)
        const allowed = Date.now()
        await expect
          .poll(() => fs.readFileSync(path.join(copy, "mozaic.toml"), "utf8").includes(CLAUDES_LABEL), {
            intervals: [50],
            timeout: 60_000,
          })
          .toBe(true)
        const saved = Date.now()
        const relabeled = await newPanelEntry(page, CLAUDES_LABEL)
        await expect(relabeled.entry).toBeVisible({ timeout: 30_000 })
        const live = Date.now() - saved
        console.log(`Claude saved ${saved - allowed} ms after Yes; ⌘P showed it ${live} ms after the save`)
        test.info().annotations.push({ type: "live", description: `${live} ms from the save to ⌘P` })
        await relabeled.close()
        expect(live).toBeLessThan(4_000)
      })

      await test.step("Merge a newer shipped web with Claude", async () => {
        const newer = (text: string) => text.replace(SHIPPED_TAB, NEWER_TAB)
        const manifest = path.join(own, "mozaic.toml")
        fs.writeFileSync(manifest, newer(fs.readFileSync(manifest, "utf8")))
        upstream.ship("extensions/web/mozaic.toml", newer, "Name web's Settings tab Web browsing")
        const now = new Date()
        fs.utimesSync(path.join(copy, "mozaic.toml"), now, now)
        const changed = page$(page).getByText("The core web changed since you copied it")
        await expect(changed).toBeVisible({ timeout: 60_000 })
        await (await focusedPanel(page, page$(page))).getByRole("button", { name: "Merge with Claude" }).click()
        await allow(page)
        await expect(changed).toBeHidden({ timeout: 60_000 })
        expect(fs.readFileSync(path.join(copy, "mozaic.toml"), "utf8")).toContain(NEWER_TAB)
      })

      await test.step("Offer web upstream", async () => {
        await (await focusedPanel(page, page$(page))).getByRole("button", { name: "Offer upstream" }).click()
        await expect(status(page).getByText("Not offered")).toBeHidden({ timeout: 120_000 })
        expect(you.gh()).toContain("pr create")
      })

      await test.step("Reset web… brings the shipped one back", async () => {
        const its = await focusedPanel(page, page$(page))
        await its.getByRole("tab", { name: "Changes" }).click()
        await its.getByRole("button", { name: "Reset to the core web…" }).click()
        await page.getByRole("alertdialog").getByRole("button", { name: "Reset to the core web" }).click()
        await expect.poll(() => fs.existsSync(copy), { timeout: 30_000 }).toBe(false)
        const shipped = await newPanelEntry(page, SHIPPED_LABEL)
        await expect(shipped.entry).toBeVisible({ timeout: 30_000 })
        await shipped.close()
      })
    })
  } finally {
    await claude.close()
    removed(you)
    fs.rmSync(path.dirname(path.dirname(own)), { recursive: true, force: true })
    fs.rmSync(upstream.root, { recursive: true, force: true })
  }
})
