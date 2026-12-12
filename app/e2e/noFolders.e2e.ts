import { test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"
import noFolders from "./noFolders.ts"

test("Files with no folders: a folder field adds one in place", async () => {
  const you = profile("no-folders")
  try {
    await inWindow(you, (page) => noFolders(page, you, process.env.SHOTS))
  } finally {
    removed(you)
  }
})
