import { test } from "@playwright/test"
import { shellFollowsItsFolder } from "./autoNames.ts"
import { inWindow, profile, removed } from "./mozaic.ts"

const SHOTS = process.env.SHOTS ?? "/tmp/mozaic-shots-auto-names"

test("A shell with no Claude is named for its folder and follows cd, and your own name wins until you clear it", async () => {
  const you = profile("auto-names-shell")
  try {
    await inWindow(you, (page) => shellFollowsItsFolder(page, you, SHOTS))
  } finally {
    removed(you)
  }
})
