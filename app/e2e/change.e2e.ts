import fs from "node:fs"
import path from "node:path"
import { expect, type Page, test } from "@playwright/test"
import {
  allow,
  bareUpstream,
  extensionRow,
  extensionsSidebar,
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
const OFFER = "mozaic ext offer web --review"
const REVIEW =
  "### Found\\n- nothing\\n### Checked\\n- mozaic test: not run (a fake Claude)\\n### Fixed\\n- nothing\\n### Left\\n- nothing\\n"

const relabel = `sed -i '' 's/${SHIPPED_LABEL}/${CLAUDES_LABEL}/' mozaic.toml && git commit -qam 'Name the web panel ${CLAUDES_LABEL}'`

const reviewIn = (prompt: string) => /write the review to `([^`]+)`/.exec(prompt)?.[1] ?? ""

const reviewAndOffer = (review: string) => `printf '${REVIEW}' > '${review}' && ${OFFER} '${review}'`

const builtSince = (folder: string, since: number) =>
  !fs.existsSync(path.join(folder, ".building")) && fs.statSync(path.join(folder, "reactor.wasm")).mtimeMs > since

const newPanelEntry = async (page: Page, label: string) => {
  const field = await openPalette(page)
  await field.fill("web")
  const entry = page.getByRole("option", { name: label })
  return { entry, close: () => page.keyboard.press("Escape") }
}

test("Change: customize a built-in, change it with Claude, see it live, merge a shipped update, make a PR, and undo it", async () => {
  const claude = await fakeClaude(({ prompt, toolResults }) => {
    if (toolResults > 0) return { text: "Done." }
    if (prompt.includes(MERGE))
      return {
        tool: "Bash",
        input: { command: "git merge shipped --no-edit -q", description: "Merge the shipped web" },
      }
    if (prompt.includes(OFFER))
      return {
        tool: "Bash",
        input: { command: reviewAndOffer(reviewIn(prompt)), description: "Review the change and offer it" },
      }
    if (prompt.includes(ASK))
      return { tool: "Bash", input: { command: relabel, description: "Rename the panel's entry" } }
    return { text: "ok" }
  })
  const { sdk, own } = sdkWithOwn("web")
  const upstream = bareUpstream()
  const you = profile("change", { api: claude.url, sdk, upstream: upstream.url })
  const copy = path.join(you.config, "extensions/web")
  const page$ = (page: Page) => extensionsSidebar(page)
  const yourChange = (page: Page) =>
    page
      .locator("[data-panel]")
      .filter({ hasText: "Your change to web" })
      .filter({ has: page.getByRole("list") })
  const steps = (page: Page) => page$(page).getByRole("list").filter({ hasText: "Copy made" })
  try {
    await inWindow(you, async (page) => {
      await test.step("Change it with your agent… web", async () => {
        await page.getByRole("button", { name: "Extensions", exact: true }).click()
        const extensions = extensionsSidebar(page)
        await extensionRow(extensions, "web").click()
        await extensions.getByRole("button", { name: "Change it with your agent…" }).click()
        await expect(steps(page).getByText(/^Built in/)).toBeVisible({ timeout: 240_000 })
        await expect(page$(page).getByRole("heading", { name: "web", exact: true })).toBeVisible()
        await expect(page$(page).getByRole("button", { name: /^Your change/ })).toHaveAttribute("aria-expanded", "true")
        await expect(page$(page).getByRole("button", { name: /^About web/ })).toHaveAttribute("aria-expanded", "false")
        await expect(page$(page).getByRole("button", { name: "Open beside your agent ›" })).toBeVisible()
        await expect(yourChange(page).getByText("Your change to web")).toBeVisible({ timeout: 60_000 })
        await expect(
          yourChange(page)
            .getByRole("list")
            .getByText(/^Built in/),
        ).toBeVisible({ timeout: 240_000 })
      })

      await test.step("Change it with your agent and see it live", async () => {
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
        await expect.poll(() => builtSince(copy, saved), { intervals: [50], timeout: 120_000 }).toBe(true)
        const built = Date.now()
        const relabeled = await newPanelEntry(page, CLAUDES_LABEL)
        await expect(relabeled.entry).toBeVisible({ timeout: 30_000 })
        const live = Date.now() - built
        console.log(
          `Claude saved ${saved - allowed} ms after Yes; it built ${built - saved} ms after the save; ⌘P showed it ${live} ms after the build`,
        )
        test.info().annotations.push({
          type: "live",
          description: `${built - saved} ms from the save to the build, ${live} ms from the build to ⌘P`,
        })
        await relabeled.close()
      })

      await test.step("Merge a newer Mozaic's web with your agent", async () => {
        const newer = (text: string) => text.replace(SHIPPED_TAB, NEWER_TAB)
        const manifest = path.join(own, "mozaic.toml")
        fs.writeFileSync(manifest, newer(fs.readFileSync(manifest, "utf8")))
        upstream.ship("extensions/web/mozaic.toml", newer, "Name web's Settings tab Web browsing")
        const now = new Date()
        fs.utimesSync(path.join(copy, "mozaic.toml"), now, now)
        const changed = page$(page).getByText("Mozaic's web changed since you copied it")
        await expect(changed).toBeVisible({ timeout: 60_000 })
        await page$(page).getByRole("button", { name: "Merge with your agent" }).click()
        await allow(page)
        await expect(changed).toBeHidden({ timeout: 60_000 })
        expect(fs.readFileSync(path.join(copy, "mozaic.toml"), "utf8")).toContain(NEWER_TAB)
      })

      await test.step("Offer web back", async () => {
        await page$(page).getByRole("button", { name: "Test", exact: true }).click()
        await expect(page$(page).getByRole("button", { name: "Make a PR…" })).toBeVisible({ timeout: 300_000 })
        await page$(page).getByRole("button", { name: "Make a PR…" }).click()
        await allow(page)
        await expect(steps(page).getByText("PR open")).toBeVisible({ timeout: 120_000 })
        expect(you.gh()).toContain("pr create")
      })

      await test.step("Undo your changes to web… brings the shipped one back", async () => {
        const its = page$(page)
        await its.getByRole("button", { name: "More actions" }).click()
        await page.getByRole("menuitem", { name: "Undo your changes…" }).click()
        await its.getByRole("button", { name: "Move my copy to the Trash" }).click()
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
