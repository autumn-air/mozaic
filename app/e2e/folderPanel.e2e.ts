import path from "node:path"
import { test } from "@playwright/test"
import { dragFolders, folderWith } from "./folderPanel.ts"
import { inWindow, profile, removed } from "./mozaic.ts"

test("Files: dragging a folder onto the canvas opens a panel of just that folder, and a file opens its own panel", async () => {
  const you = profile("folder-drag")
  try {
    const repo = folderWith(path.join(you.root, "home"))
    await inWindow(you, (page) => dragFolders(page, you, repo, process.env.SHOTS))
  } finally {
    removed(you)
  }
})
