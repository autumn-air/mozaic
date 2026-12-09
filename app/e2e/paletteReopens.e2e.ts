import path from "node:path"
import { test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"
import { filesIn } from "./paletteFiles.ts"
import { paletteReopens } from "./paletteReopens.ts"

test("⌘P opens again after every way of closing it: Escape, a file, a command, and Keep", async () => {
  const you = profile("palette-again")
  try {
    const folder = path.join(you.root, "home")
    filesIn(folder)
    await inWindow(you, (page) => paletteReopens(page, you, folder))
  } finally {
    removed(you)
  }
})
