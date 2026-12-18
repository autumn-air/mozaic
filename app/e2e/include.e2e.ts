import { test } from "@playwright/test"
import include from "./include.ts"
import { inWindow, profile, removed } from "./mozaic.ts"

test("An include follows another extension's data as it changes, and says quietly what it can't show", async () => {
  const you = profile("include")
  try {
    await inWindow(you, (page) => include(page, you, process.env.SHOTS))
  } finally {
    removed(you)
  }
})
