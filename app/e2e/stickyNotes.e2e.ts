import { test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"
import { writesStickyNotes } from "./stickyNotes.ts"

test("Sticky notes and the notepad save as you type and continue lists", async () => {
  const you = profile("sticky-notes")
  try {
    await inWindow(you, (page) => writesStickyNotes(page, you))
  } finally {
    removed(you)
  }
})
