import fs from "node:fs"
import path from "node:path"
import { test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"
import { boardFillsItsSplit } from "./splitBoard.ts"

test("Board in a split: the board fills the panel, and a chosen page takes turns with it below 860 points", async () => {
  const you = profile("split-board")
  try {
    await inWindow(you, (page) => boardFillsItsSplit(page, you, process.env.SPLIT_SHOTS))
  } finally {
    removed(you)
  }
})

test("Board in a split: 860 points or wider, a chosen page sits beside the board", async () => {
  const you = profile("split-wide")
  try {
    fs.writeFileSync(path.join(you.config, "settings.toml"), '[extensions."mozaic:canvas"]\npanel-width = 1000\n')
    await inWindow(you, (page) => boardFillsItsSplit(page, you, process.env.SPLIT_SHOTS, true))
  } finally {
    removed(you)
  }
})
