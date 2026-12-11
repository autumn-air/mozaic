import { test } from "@playwright/test"
import { emphasis } from "./emphasis.ts"
import { inWindow, profile, removed } from "./mozaic.ts"

test("Emphasis: a sketch's buttons draw in the emphasis and with the icon they ask for, a menu entry shows its shortcut, and a caption is a muted line", async () => {
  const you = profile("emph")
  try {
    await inWindow(you, (page) => emphasis(page, you))
  } finally {
    removed(you)
  }
})
