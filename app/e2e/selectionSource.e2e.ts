import { test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"
import { selectedTextNamesItsSource } from "./selectionSource.ts"

test("Selection: text copied as context says its command, sketch heading, or file and line", async () => {
  const you = profile("srcline")
  try {
    await inWindow(you, (page, app) => selectedTextNamesItsSource(page, app, you))
  } finally {
    removed(you)
  }
})
