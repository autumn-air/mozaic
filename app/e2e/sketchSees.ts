import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, type Page } from "@playwright/test"
import { type Profile, REPO } from "./mozaic.ts"
import { showSketch, tool } from "./tools.ts"

const pictureWidth = (file: string) => fs.readFileSync(file).readUInt32BE(16)

const sketchFile = (folder: string) => {
  const file = path.join(folder, "seen.sketch.json")
  const blocks = [{ heading: "What the agent sees" }, { text: "A line of words that a narrow panel wraps." }]
  fs.writeFileSync(file, JSON.stringify({ sketch: 1, title: "Seen", terminal: REPO, blocks }))
  return file
}

const watchSizes = (page: Page, title: string) =>
  page.evaluate((name) => {
    const frame = [...document.querySelectorAll<HTMLElement>("section.tp[data-panel]")].find((each) =>
      each.textContent?.includes(name),
    )
    if (!frame) throw new Error("no panel")
    const seen = new Set<string>()
    const note = () => {
      const { x, y, width, height } = frame.getBoundingClientRect()
      seen.add(`${x},${y},${width},${height},${frame.style.zIndex}`)
    }
    note()
    const watching = setInterval(note, 10)
    const observer = new ResizeObserver(note)
    observer.observe(frame)
    ;(window as unknown as { stopWatching: () => string[] }).stopWatching = () => {
      clearInterval(watching)
      observer.disconnect()
      note()
      return [...seen]
    }
  }, title)

export const sketchSeesItsPanel = async (page: Page, you: Profile) => {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "mz-sketch-sees-"))
  const file = sketchFile(folder)
  try {
    await showSketch(page, you, file)
    const frame = page.locator("section[data-panel]").filter({ hasText: "What the agent sees" }).first()
    await expect(frame).toBeVisible()
    await watchSizes(page, "What the agent sees")
    const seen = JSON.parse(await tool(you, "reads", "sketch_see", { path: file })) as {
      canvas: string
      narrow: string
    }
    const moved = await page.evaluate(() => (window as unknown as { stopWatching: () => string[] }).stopWatching())
    expect(moved).toHaveLength(1)
    expect(fs.existsSync(seen.canvas)).toBe(true)
    expect(fs.existsSync(seen.narrow)).toBe(true)
    expect(pictureWidth(seen.narrow)).toBeLessThan(pictureWidth(seen.canvas))
  } finally {
    fs.rmSync(file, { force: true })
    fs.rmdirSync(folder)
  }
}

export const sketchSeesFromAnotherWorkspace = async (page: Page, you: Profile) => {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "mz-sketch-sees-"))
  const file = sketchFile(folder)
  try {
    await showSketch(page, you, file)
    const frame = page.locator("section[data-panel]").filter({ hasText: "What the agent sees" })
    await expect(frame.first()).toBeVisible()
    const panel = await frame.first().getAttribute("data-panel")
    const left = page.getByRole("complementary", { name: "Left sidebar" })
    await left.getByRole("button", { name: "New workspace" }).click()
    await page.getByPlaceholder("Name").fill("Away")
    await page.keyboard.press("Enter")
    await expect(frame).toHaveCount(0)
    const seen = JSON.parse(await tool(you, "reads", "sketch_see", { path: file })) as {
      canvas: string
      narrow: string
    }
    expect(pictureWidth(seen.narrow)).toBeLessThan(pictureWidth(seen.canvas))
    const bare = panel?.replace(/^panel:/, "")
    expect(fs.existsSync(await tool(you, "reads", "sketch_see_panel", { panel: bare }))).toBe(true)
    await expect(tool(you, "reads", "sketch_see_panel", { panel: "panel:nowhere" })).rejects.toThrow(
      "workspace_list_panels",
    )
    return seen
  } finally {
    fs.rmSync(file, { force: true })
    fs.rmdirSync(folder)
  }
}
