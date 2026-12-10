import { test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"
import { tooltips } from "./tooltips.ts"

test("Tooltips: a button's tip shows on hover in Mozaic's own style, moves to the next button at once, and Escape hides it", async () => {
  const you = profile("tips")
  try {
    await inWindow(you, (page) => tooltips(page))
  } finally {
    removed(you)
  }
})
