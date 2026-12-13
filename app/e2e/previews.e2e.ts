import { test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"
import { previews } from "./previews.ts"

test("Files and each Claude have their own preview, and Keep or typing keeps one", async () => {
  const you = profile("previews")
  try {
    await inWindow(you, (page) => previews(page, you, process.env.SHOTS))
  } finally {
    removed(you)
  }
})
