import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"
import { showSketch } from "./tools.ts"

test("States: a listing with nothing in it draws the empty block, its first sentence as the title", async () => {
  const you = profile("states")
  try {
    await inWindow(you, async (page) => {
      await page.getByRole("navigation", { name: "Left rail" }).getByRole("button", { name: "Sketches" }).click()
      const left = page.getByRole("complementary", { name: "Left sidebar" })
      const empty = left.locator(".kit-empty")
      await expect(empty.locator("b")).toHaveText("No sketches yet")
      await expect(empty.locator(".kit-empty-detail")).toHaveText(
        "Ask your agent to draw one, or save one in your sketches folder.",
      )
      await expect(left.locator(".kit-skeleton")).toHaveCount(0)
    })
  } finally {
    removed(you)
  }
})

test("States: a board column with nothing in it draws the empty block, as a listing does", async () => {
  const you = profile("states")
  const folder = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), "mz-states-")))
  const file = path.join(folder, "board.sketch.json")
  const column = (key: string, title: string, empty: string | null, cards: readonly object[]) => ({
    key,
    title,
    empty,
    cards,
  })
  const board = {
    label: "Work",
    columns: [
      column("todo", "To do", "Nothing waiting. Drag a card here to plan it.", []),
      column("doing", "Doing", null, [{ key: "a", title: "A card", kind: null, color: null, people: [], badges: [] }]),
    ],
  }
  fs.writeFileSync(file, JSON.stringify({ sketch: 1, title: "Work", blocks: [{ board }] }))
  try {
    await inWindow(you, async (page) => {
      await showSketch(page, you, file)
      const empty = page.locator(".kit-board .board-cards .kit-empty")
      await expect(empty).toHaveCount(1)
      await expect(empty.locator("b")).toHaveText("Nothing waiting")
      await expect(empty.locator(".kit-empty-detail")).toHaveText("Drag a card here to plan it.")
    })
  } finally {
    removed(you)
    fs.rmSync(file, { force: true })
    fs.rmdirSync(folder)
  }
})
