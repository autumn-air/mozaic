import { test } from "@playwright/test"
import { groupFolds } from "./groupFolds.ts"
import { inWindow, profile, removed } from "./mozaic.ts"

test("Group folds: a fold in the Extensions list stays when you close and reopen it, and a search shows its matches", async () => {
  const you = profile("folds")
  try {
    await inWindow(you, (page) => groupFolds(page))
  } finally {
    removed(you)
  }
})
