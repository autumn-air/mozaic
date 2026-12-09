import { test } from "@playwright/test"
import { findReferences } from "./findReferences.ts"
import { inWindow, profile, removed } from "./mozaic.ts"

test("Find references shows where a name is used in a panel beside the file, from the menu, ⇧F12, ⌘P, and for Claude", async () => {
  const you = profile("refs")
  try {
    await inWindow(you, (page) => findReferences(page, you, process.env.FIND_REFERENCES_SHOTS))
  } finally {
    removed(you)
  }
})
