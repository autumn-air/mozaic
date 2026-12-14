import fs from "node:fs"
import path from "node:path"
import { expect, type Locator, type Page } from "@playwright/test"
import { focusedPanel, type Profile } from "./mozaic.ts"

const emptySpot = (page: Page) =>
  page.locator(".canvas").evaluate((canvas) => {
    const box = canvas.getBoundingClientRect()
    const bare = (x: number, y: number) => {
      const under = document.elementFromPoint(x, y)
      return under !== null && canvas.contains(under) && !under.closest("section, button, header, [role=toolbar]")
    }
    const clear = (x: number, y: number) => [-24, 0, 24].every((dx) => [-24, 0, 24].every((dy) => bare(x + dx, y + dy)))
    for (let y = box.top + 120; y < box.bottom - 80; y += 30)
      for (let x = box.left + 60; x < box.right - 60; x += 30)
        if (clear(x, y)) return { x: x - box.left, y: y - box.top }
    throw new Error("the canvas has no empty spot")
  })

const newPanel = async (page: Page, label: string) => {
  await page.locator(".canvas").click({ button: "right", position: await emptySpot(page) })
  await page.getByRole("menuitem", { name: "New panel" }).hover()
  await page.getByRole("menuitem", { name: label }).first().click()
}

const typed = async (page: Page, panel: Locator, keys: readonly string[]) => {
  await (await focusedPanel(page, panel)).locator(".cm-content").click()
  for (const key of keys) {
    if (key === "Enter" || key === "Backspace") await page.keyboard.press(key)
    else await page.keyboard.type(key)
  }
}

const tintOf = (panel: Locator) => panel.evaluate((frame: HTMLElement) => frame.style.getPropertyValue("--tint"))

const colored = async (page: Page, panel: Locator, color: string) => {
  await panel.getByRole("button", { name: /^Actions for/ }).click()
  await page.getByRole("group", { name: "Color" }).getByRole("menuitemradio", { name: color }).click()
}

const savedIn = (folder: string) => {
  const files = fs.existsSync(folder) ? fs.readdirSync(folder).filter((name) => name.endsWith(".md")) : []
  return files.map((name) => fs.readFileSync(path.join(folder, name), "utf8"))
}

export const writesStickyNotes = async (page: Page, you: Profile, shots?: string) => {
  const home = you.env.HOME ?? ""
  const stickies = path.join(home, "Notes/Stickies")
  await expect(page.locator(".canvas")).toBeVisible()
  await newPanel(page, "New Sticky note")
  const sticky = page.locator("section.tp.tinted").first()
  await expect(sticky).toBeVisible()
  expect(await sticky.evaluate((panel) => [panel.style.width, panel.style.height])).toEqual(["280px", "240px"])
  await typed(page, sticky, ["- milk", "Enter", "eggs", "Enter", "Enter", "Done"])
  await expect.poll(() => savedIn(stickies)).toEqual(["- milk\n- eggs\nDone"])
  await expect(sticky.locator("header")).toContainText("milk")
  if (shots) await page.screenshot({ path: path.join(shots, "sticky.png") })
  await colored(page, sticky, "Green")
  await expect.poll(() => tintOf(sticky)).toBe("var(--green)")

  await newPanel(page, "New Sticky note")
  await expect(page.locator("section.tp.tinted")).toHaveCount(2)
  await expect.poll(() => savedIn(stickies).length).toBe(2)
  await expect.poll(() => tintOf(page.locator("section.tp.tinted").nth(1))).toBe("var(--yellow)")
  await expect.poll(() => tintOf(sticky)).toBe("var(--green)")
  if (shots) await page.screenshot({ path: path.join(shots, "colors.png") })

  await newPanel(page, "New Notepad")
  const notepad = page.getByRole("region", { name: "Notepad" })
  await expect(notepad).toBeVisible()
  await typed(page, notepad, ["1. plan", "Enter", "build"])
  const notes = path.join(home, "Notes/Mozaic.md")
  await expect.poll(() => (fs.existsSync(notes) ? fs.readFileSync(notes, "utf8") : "")).toBe("1. plan\n2. build")
  if (shots) await page.screenshot({ path: path.join(shots, "notepad.png") })
}

export default (page: Page, you: Profile) => writesStickyNotes(page, you, process.env.SHOTS)
