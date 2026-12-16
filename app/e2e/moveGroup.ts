import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, type Locator, type Page } from "@playwright/test"
import { focusedPanel, menuCommand, settled } from "./mozaic.ts"

const panels = (page: Page) => page.locator("section[data-panel]")

const ids = (page: Page) => panels(page).evaluateAll((all) => all.map((each) => each.getAttribute("data-panel") ?? ""))

const newTerminal = async (page: Page) => {
  const before = new Set(await ids(page))
  await menuCommand(page, "new-terminal")
  await expect.poll(async () => (await ids(page)).filter((id) => !before.has(id)).length).toBe(1)
  const [made] = (await ids(page)).filter((id) => !before.has(id))
  const panel = page.locator(`section[data-panel="${made}"]`)
  await settled(panel)
  return { id: made ?? "", panel }
}

const typed = async (page: Page, panel: Locator, line: string) => {
  await focusedPanel(page, panel)
  await panel.click()
  await page.keyboard.type(line)
  await page.keyboard.press("Enter")
}

const sentinel = (folder: string, name: string) => path.join(folder, name)

const waitFor = (file: string) => expect.poll(() => fs.existsSync(file), { timeout: 30_000 }).toBe(true)

const alive = (pid: number) => {
  try {
    process.kill(pid, 0)
    return true
  } catch {
    return false
  }
}

export const moveGroup = async (page: Page, shots?: string) => {
  const shot = async (name: string) => {
    if (!shots) return
    fs.mkdirSync(shots, { recursive: true })
    await page.screenshot({ path: path.join(shots, `${name}.png`), scale: "css" })
  }
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "mz-mg-"))
  try {
    await expect(page.locator(".canvas")).toBeVisible()
    await expect(panels(page)).toHaveCount(1, { timeout: 60_000 })
    const [startId = ""] = await ids(page)
    const first = { id: startId, panel: page.locator(`section[data-panel="${startId}"]`) }
    const second = await newTerminal(page)
    await page.getByRole("button", { name: "Fit all panels" }).click()
    await page.waitForTimeout(600)

    await typed(page, first.panel, `echo $$ > ${sentinel(folder, "pid")}`)
    await waitFor(sentinel(folder, "pid"))
    const pid = Number(fs.readFileSync(sentinel(folder, "pid"), "utf8").trim())
    expect(alive(pid)).toBe(true)

    await page.getByRole("button", { name: "Group", exact: true }).click()
    const frame = page.locator(".gframe")
    await expect(frame).toHaveCount(1)
    await expect(frame).toContainText("2 panels")
    const NAME = ((await frame.locator(".gframe-name").textContent()) ?? "").trim()
    await first.panel
      .getByRole("button", { name: /^Actions for/ })
      .first()
      .click()
    await expect(page.getByRole("menuitem", { name: "Unlink from" })).toBeVisible()
    await shot("single-panel-menu")
    await page.keyboard.press("Escape")
    await frame.locator("header").click({ button: "right", position: { x: 80, y: 10 } })
    const item = page.getByRole("menuitem", { name: "Move to New Workspace" })
    await expect(item).toBeVisible()
    await shot("move-group-menu")
    await item.click()

    const sidebar = page.getByRole("complementary", { name: "Left sidebar" })
    await expect(sidebar.getByText(NAME, { exact: true })).toBeVisible({ timeout: 20_000 })
    await expect(page.locator(".gframe", { hasText: NAME })).toBeVisible()
    await expect(page.locator(".gframe", { hasText: "2 panels" })).toBeVisible()
    await expect(page.locator(`section[data-panel="${first.id}"]`)).toBeVisible()
    await expect(page.locator(`section[data-panel="${second.id}"]`)).toBeVisible()
    await expect(panels(page)).toHaveCount(2)
    await page.waitForTimeout(800)
    await expect(async () => {
      const view = await page.locator(".canvas").boundingBox()
      expect(view).not.toBeNull()
      for (const id of [first.id, second.id]) {
        const box = await page.locator(`section[data-panel="${id}"]`).boundingBox()
        expect(box).not.toBeNull()
        if (!view || !box) return
        expect(box.x).toBeGreaterThanOrEqual(view.x)
        expect(box.y).toBeGreaterThanOrEqual(view.y)
        expect(box.x + box.width).toBeLessThanOrEqual(view.x + view.width + 1)
        expect(box.y + box.height).toBeLessThanOrEqual(view.y + view.height + 1)
      }
    }).toPass()
    await shot("move-group-new-workspace")

    expect(alive(pid)).toBe(true)
    await typed(page, first.panel, `echo still here > ${sentinel(folder, "after")}`)
    await waitFor(sentinel(folder, "after"))

    await expect(sidebar.getByRole("button", { name: `Open ${NAME}` })).toContainText("2 panels")
    await sidebar.getByRole("button", { name: "Open Main" }).click()
    await expect(page.getByText("Right-click for a new panel")).toBeVisible()
    await expect(panels(page)).toHaveCount(0)
    await expect(page.locator(".gframe")).toHaveCount(0)
    await sidebar.getByRole("button", { name: `Open ${NAME}` }).click()
    await expect(panels(page)).toHaveCount(2)
  } finally {
    fs.rmSync(folder, { recursive: true, force: true })
  }
}

export default (page: Page) => moveGroup(page, "/tmp/move-group-shots")
