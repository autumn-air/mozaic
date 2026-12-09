import { test } from "@playwright/test"
import { graphChangesShow } from "./graphChanges.ts"
import { inWindow, profile, removed } from "./mozaic.ts"

test("Graph: added, changed, and removed show tinted or outlined as Settings says, with a key only when used", async () => {
  const you = profile("graph-chg")
  try {
    await inWindow(you, (page) => graphChangesShow(page, you))
  } finally {
    removed(you)
  }
})
