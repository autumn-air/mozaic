import fs from "node:fs"
import http from "node:http"
import type { AddressInfo } from "node:net"
import os from "node:os"
import path from "node:path"
import type { ElectronApplication, Page } from "@playwright/test"
import { expect } from "@playwright/test"
import { focusedPanel, mozaic, type Profile, REPO } from "./mozaic.ts"
import { showSketch } from "./tools.ts"

const LINK = "a local test page"

const served = async () => {
  const server = http.createServer((_, response) => {
    response.setHeader("content-type", "text/html")
    response.end("<title>Linked</title><h1>linked</h1>")
  })
  await new Promise<void>((done) => server.listen(0, "127.0.0.1", done))
  return { server, origin: `http://127.0.0.1:${(server.address() as AddressInfo).port}` }
}

const sketchWith = (folder: string, url: string) => {
  const file = path.join(folder, "links.sketch.json")
  const blocks = [{ heading: "A link" }, { markdown: `Read [${LINK}](${url}) next.` }]
  fs.writeFileSync(file, JSON.stringify({ sketch: 1, title: "A link", terminal: REPO, blocks }))
  return file
}

const choose = (you: Profile, value: string) =>
  mozaic(you, ["setting", "mozaic:canvas", "links-you-click", JSON.stringify(value)])

const stubbedBrowser = (app: ElectronApplication) =>
  app.evaluate(({ shell }) => {
    const opened: string[] = []
    Object.assign(globalThis, { openedInBrowser: opened })
    shell.openExternal = async (url: string) => {
      opened.push(url)
    }
  })

const openedInBrowser = (app: ElectronApplication) =>
  app.evaluate(() => (globalThis as unknown as { openedInBrowser: string[] }).openedInBrowser)

export const linksOpenWhereYouChoose = async (page: Page, app: ElectronApplication, you: Profile) => {
  const { server, origin } = await served()
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "mz-links-"))
  const url = `${origin}/one`
  const webPages = page.locator("webview")
  try {
    await stubbedBrowser(app)
    await showSketch(page, you, sketchWith(folder, url))
    const sketch = page.locator("section[data-panel]").filter({ hasText: "A link" }).first()
    await expect(sketch).toBeVisible()
    const link = async () => (await focusedPanel(page, sketch)).getByRole("link", { name: LINK })

    const menu = page.getByRole("menu", { name: "Open link" })
    await (await link()).click()
    await expect(menu).toBeVisible({ timeout: 30_000 })
    await page.keyboard.press("Escape")
    await expect(menu).toBeHidden()
    expect(await openedInBrowser(app)).toEqual([])

    choose(you, "openInBrowser")
    await (await link()).click()
    await expect.poll(() => openedInBrowser(app)).toEqual([url])
    await expect(webPages).toHaveCount(0)

    choose(you, "openInMozaic")
    await (await link()).click({ timeout: 30_000 })
    await expect(webPages).toHaveCount(1, { timeout: 30_000 })
    expect(await openedInBrowser(app)).toEqual([url])
    await expect(page.locator('section[data-panel][aria-label*="127.0.0.1"]')).toBeVisible()

    await page
      .locator('section[data-panel][aria-label*="127.0.0.1"]')
      .getByRole("button", { name: /^Close/ })
      .first()
      .click()
    await expect(webPages).toHaveCount(0)
    await page.getByRole("button", { name: "Fit all panels" }).click()

    choose(you, "ask")
    await (await link()).click({ timeout: 30_000 })
    await expect(menu).toBeVisible({ timeout: 30_000 })
    await expect(menu.getByRole("menuitem")).toHaveText(["Open in Mozaic", "Open in browser"])
    await expect(menu.getByRole("menuitem", { name: "Open in Mozaic" })).toBeFocused()
    await page.keyboard.press("Escape")
    await expect(menu).toBeHidden()
    await expect(webPages).toHaveCount(0)
    expect(await openedInBrowser(app)).toEqual([url])

    await (await link()).click()
    await page.keyboard.press("Enter")
    await expect(webPages).toHaveCount(1)
    await page.getByRole("button", { name: "Fit all panels" }).click()

    await (await link()).click()
    await menu.getByRole("menuitem", { name: "Open in browser" }).click()
    await expect.poll(() => openedInBrowser(app)).toEqual([url, url])
  } finally {
    fs.rmSync(path.join(folder, "links.sketch.json"), { force: true })
    fs.rmdirSync(folder)
    server.close()
  }
}

export const lookAtAsk = async (page: Page, you: Profile, shots: string) => {
  const { server, origin } = await served()
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "mz-links-"))
  try {
    await showSketch(page, you, sketchWith(folder, `${origin}/one`))
    const sketch = page.locator("section[data-panel]").filter({ hasText: "A link" }).first()
    await expect(sketch).toBeVisible()
    choose(you, "ask")
    await (await focusedPanel(page, sketch)).getByRole("link", { name: LINK }).click({ timeout: 30_000 })
    await expect(page.getByRole("menu", { name: "Open link" })).toBeVisible({ timeout: 30_000 })
    fs.mkdirSync(shots, { recursive: true })
    await page.screenshot({ path: path.join(shots, "ask-popover.png") })
    await page.keyboard.press("Escape")
  } finally {
    fs.rmSync(path.join(folder, "links.sketch.json"), { force: true })
    fs.rmdirSync(folder)
    server.close()
  }
}

export default (page: Page, you: Profile) => lookAtAsk(page, you, "/tmp/mozaic-shots-link-opening")
