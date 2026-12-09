import path from "node:path"
import { test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"
import { nestedFolders, removeFolders } from "./removeFolder.ts"

test("Files: every folder of a workspace, nested ones included, can be removed and stays removed", async () => {
  const you = profile("remove-folder")
  try {
    const folders = nestedFolders(path.join(you.root, "home"))
    await inWindow(you, (page) => removeFolders(page, you, folders))
  } finally {
    removed(you)
  }
})
