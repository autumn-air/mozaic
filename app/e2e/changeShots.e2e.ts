import fs from "node:fs"
import path from "node:path"
import { expect, type Locator, type Page, type TestInfo, test } from "@playwright/test"
import { changesAsked, changesAskedFixture, repliesDrafted } from "./changesAsked.ts"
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
const MERGE = "git merge shipped"
const ASK = "Rename the web panel's menu entry to Open a page on the web"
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

const shotsDir = (testInfo: TestInfo) => process.env.SHOTS ?? testInfo.outputPath("change-shots")

const shotsOf = (dir: string) => async (page: Page, name: string) => {
  fs.mkdirSync(dir, { recursive: true })
  await page.screenshot({ path: path.join(dir, `${name}.png`) })
}

const sidebarShotsOf = (dir: string) => async (page: Page, name: string) => {
  fs.mkdirSync(dir, { recursive: true })
  const box = await extensionsSidebar(page).boundingBox()
  await page.screenshot({ path: path.join(dir, `${name}.png`), clip: box ?? undefined })
}

const atTheSteps = (page: Page) =>
  extensionsSidebar(page)
    .getByRole("button", { name: /^Your change/ })
    .evaluate((heading) => heading.scrollIntoView({ block: "start" }))

const openSettings = async (page: Page) => {
  const typing = await openPalette(page)
  await typing.fill("settings")
  await page
    .getByRole("option", { name: /^Settings…/ })
    .first()
    .click()
  const dialog = page.getByRole("dialog", { name: "Settings" })
  await expect(dialog).toBeVisible()
  return dialog
}

test("Change shots: a picture of each step of a change becoming a pull request", async () => {
  const testInfo = test.info()
  const shot = shotsOf(shotsDir(testInfo))
  const sideShot = sidebarShotsOf(shotsDir(testInfo))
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
  const you = profile("shots", { api: claude.url, sdk, upstream: upstream.url })
  const copy = path.join(you.config, "extensions/web")
  const page$ = (page: Page) => extensionsSidebar(page)
  const steps = (page: Page) => page$(page).getByRole("list").filter({ hasText: "Copy made" })
  try {
    await inWindow(you, async (page) => {
      await test.step("01 an extension's page", async () => {
        await page.getByRole("button", { name: "Extensions", exact: true }).click()
        const extensions = extensionsSidebar(page)
        await extensionRow(extensions, "web").click()
        await expect(extensions.getByRole("button", { name: "Change it with your agent…" })).toBeVisible()
        await sideShot(page, "01-extension-page")
      })

      await test.step("02 the Core changes setting", async () => {
        const dialog = await openSettings(page)
        await dialog.getByRole("textbox", { name: "Search settings" }).fill("core changes")
        await expect(dialog.getByText("Core changes").first()).toBeVisible()
        await shot(page, "02-core-changes-setting")
        await page.keyboard.press("Escape")
        await expect(dialog).toBeHidden()
      })

      await test.step("03 your copy", async () => {
        const extensions = extensionsSidebar(page)
        await extensions.getByRole("button", { name: "Change it with your agent…" }).click()
        await expect(steps(page).getByText(/^Built in/)).toBeVisible({ timeout: 240_000 })
        await expect(page$(page).getByRole("heading", { name: "web", exact: true })).toBeVisible()
        await shot(page, "03-your-copy")
      })

      await test.step("04 your agent makes the change", async () => {
        const input = page.getByRole("textbox", { name: "Terminal input" })
        await focusedPanel(page, page.locator("[data-panel]").filter({ has: input }))
        await input.click()
        await page.keyboard.type("@")
        await page.getByRole("textbox", { name: "Claude" }).fill(ASK)
        await page.keyboard.press("Enter")
        await allow(page)
        await expect
          .poll(() => fs.readFileSync(path.join(copy, "mozaic.toml"), "utf8").includes(CLAUDES_LABEL), {
            intervals: [50],
            timeout: 60_000,
          })
          .toBe(true)
        await shot(page, "04-agent-makes-the-change")
      })

      await test.step("05 it rebuilds on save", async () => {
        const saved = Date.now() - 5_000
        await expect.poll(() => builtSince(copy, saved), { intervals: [50], timeout: 120_000 }).toBe(true)
        const relabeled = await newPanelEntry(page, CLAUDES_LABEL)
        await expect(relabeled.entry).toBeVisible({ timeout: 30_000 })
        await relabeled.close()
        await shot(page, "05-rebuilt")
      })

      await test.step("06 Mozaic's update to merge", async () => {
        const newer = (text: string) => text.replace(SHIPPED_TAB, NEWER_TAB)
        const manifest = path.join(own, "mozaic.toml")
        fs.writeFileSync(manifest, newer(fs.readFileSync(manifest, "utf8")))
        upstream.ship("extensions/web/mozaic.toml", newer, "Name web's Settings tab Web browsing")
        const now = new Date()
        fs.utimesSync(path.join(copy, "mozaic.toml"), now, now)
        const changed = page$(page).getByText("The built-in web has an update")
        await expect(changed).toBeVisible({ timeout: 60_000 })
        await shot(page, "06-mozaics-update-to-merge")
        await page$(page).getByRole("button", { name: "Merge with your agent" }).click()
        await allow(page)
        await expect(changed).toBeHidden({ timeout: 60_000 })
      })

      await test.step("07 make a PR", async () => {
        await page$(page).getByRole("button", { name: "Test", exact: true }).click()
        await expect(page$(page).getByRole("button", { name: "Make a PR…" })).toBeVisible({ timeout: 300_000 })
        const offer = page$(page).getByRole("button", { name: "Make a PR…" })
        await atTheSteps(page)
        await sideShot(page, "07-kept-and-ready")
        await page$(page).getByRole("button", { name: "More actions" }).click()
        const inMenu = page.getByRole("menuitem", { name: "Make a PR…" })
        await expect(offer.or(inMenu).first()).toBeVisible({ timeout: 60_000 })
        await shot(page, "07-offer-it-back")
        if (await inMenu.isVisible()) await inMenu.click()
        else {
          await page.keyboard.press("Escape")
          await offer.click()
        }
      })

      await test.step("08 the agent reviews it", async () => {
        const allowButton = page.getByRole("button", { name: /^(Yes|Allow|Allow once)$/ }).first()
        await allowButton.waitFor({ timeout: 120_000 })
        await shot(page, "08-agent-reviews")
        await allow(page)
      })

      await test.step("09 offered as a pull request", async () => {
        await expect(steps(page).getByText("PR open")).toBeVisible({ timeout: 120_000 })
        expect(you.gh()).toContain("pr create")
        await shot(page, "09-offered-as-a-pull-request")
      })

      await test.step("10 your copy says offered", async () => {
        await atTheSteps(page)
        await sideShot(page, "10-your-copy-says-offered")
      })

      await test.step("11 the copy goes to the Trash", async () => {
        const its = page$(page)
        await its.getByRole("button", { name: "More actions" }).click()
        await page.getByRole("menuitem", { name: "Undo your changes…" }).click()
        await expect(its.getByRole("button", { name: "Move my copy to the Trash" })).toBeVisible()
        await shot(page, "11-copy-to-the-trash")
        await its.getByRole("button", { name: "Move my copy to the Trash" }).click()
        await expect.poll(() => fs.existsSync(copy), { timeout: 30_000 }).toBe(false)
        await shot(page, "12-copy-gone")
      })
    })
  } finally {
    await claude.close()
    removed(you)
    fs.rmSync(path.dirname(path.dirname(own)), { recursive: true, force: true })
    fs.rmSync(upstream.root, { recursive: true, force: true })
    console.log(`change shots: ${shotsDir(testInfo)}`)
  }
})

test("Change shots: a picture of changes asked and the drafted replies", async () => {
  const testInfo = test.info()
  const shot = shotsOf(shotsDir(testInfo))
  const sideShot = sidebarShotsOf(shotsDir(testInfo))
  const fixture = await changesAskedFixture()
  const you = profile("shots-asked", fixture.options)
  try {
    await inWindow(you, async (page) => {
      const picture = async (name: string, within?: Locator) => {
        if (within) return
        if (name === "inbox") return shot(page, "asked-inbox")
        await atTheSteps(page)
        await sideShot(page, `asked-${name}`)
      }
      await changesAsked(page, you, picture)
      await repliesDrafted(page, you, picture)
    })
  } finally {
    await fixture.cleanup(you)
    console.log(`change shots: ${shotsDir(testInfo)}`)
  }
})
