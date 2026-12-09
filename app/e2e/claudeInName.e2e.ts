import { test } from "@playwright/test"
import { claudeInName } from "./claudeInName.ts"
import { inWindow, profile, removed } from "./mozaic.ts"

test("Claude in: a terminal you rename is listed by its panel's name, and by its folder again when unnamed", async () => {
  const you = profile("claude-in-name")
  try {
    await inWindow(you, (page) => claudeInName(page, you))
  } finally {
    removed(you)
  }
})
