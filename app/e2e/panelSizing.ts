import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, type Locator, type Page } from "@playwright/test"
import { mozaic, type Profile } from "./mozaic.ts"
import { tool } from "./tools.ts"

const choose = (you: Profile, value: string) =>
  mozaic(you, ["setting", "mozaic:canvas", "panel-sizing", JSON.stringify(value)])

const files = (folder: string, name: string) => {
  const lines = (count: number) => Array.from({ length: count }, (_, at) => `line ${at + 1} of ${name}`).join("\n")
  const short = path.join(folder, `${name}-short.txt`)
  const long = path.join(folder, `${name}-long.txt`)
  fs.writeFileSync(short, lines(3))
  fs.writeFileSync(long, lines(400))
  return { short, long }
}

const panelFor = (page: Page, file: string) => page.locator(`section[data-panel][aria-label*="${path.basename(file)}"]`)

const heightOf = async (panel: Locator) => {
  await expect(panel).toBeVisible()
  const found = await panel.boundingBox()
  if (!found) throw new Error("it isn't on screen")
  return found.height
}

const openedHeights = async (page: Page, you: Profile, opened: { short: string; long: string }, shot?: string) => {
  const first = await page.locator("section[data-panel]").first().getAttribute("data-panel")
  const terminal = first?.replace(/^panel:/, "")
  await tool(you, "acts", "file_show", { path: opened.short, terminal })
  const short = await heightOf(panelFor(page, opened.short))
  await tool(you, "acts", "file_show", { path: opened.long, terminal })
  const long = await heightOf(panelFor(page, opened.long))
  if (shot) {
    await panelFor(page, opened.short).screenshot({ path: shot.replace(/\.png$/, "-short.png") })
    await panelFor(page, opened.long).screenshot({ path: shot.replace(/\.png$/, "-long.png") })
  }
  return { short, long }
}

export const panelSizing = async (page: Page, you: Profile, shots?: string) => {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "mz-panel-sizing-"))
  try {
    await expect(page.locator(".canvas")).toBeVisible()
    if (shots) fs.mkdirSync(shots, { recursive: true })
    const fixed = await openedHeights(page, you, files(folder, "fixed"), shots && path.join(shots, "fixed.png"))
    expect(Math.abs(fixed.short - fixed.long)).toBeLessThan(2)

    choose(you, "fitToContent")
    choose(you, "fitToContent")
    await page.waitForTimeout(750)
    const fit = await openedHeights(page, you, files(folder, "fitted"), shots && path.join(shots, "fit.png"))
    expect(fit.short).toBeLessThan(fit.long * 0.8)
    expect(Math.abs(fit.long - fixed.long)).toBeLessThan(2)

    choose(you, "fixed")
    choose(you, "fixed")
    mozaic(you, ["setting", "mozaic:canvas", "panel-sizes.file.opens", JSON.stringify("fitToContent")])
    await page.waitForTimeout(750)
    const own = await openedHeights(page, you, files(folder, "kind"))
    expect(own.short).toBeLessThan(own.long * 0.8)
  } finally {
    for (const name of fs.readdirSync(folder)) fs.rmSync(path.join(folder, name))
    fs.rmdirSync(folder)
  }
}

export default (page: Page, you: Profile) => panelSizing(page, you, process.env.PANEL_SIZING_SHOTS)
