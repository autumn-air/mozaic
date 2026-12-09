import { test } from "@playwright/test"
import { linksOpenWhereYouChoose } from "./links.ts"
import { inWindow, profile, removed } from "./mozaic.ts"

test("Links: a clicked web link opens in the browser, in a panel beside, or after asking, as Settings says", async () => {
  const you = profile("links")
  try {
    await inWindow(you, (page, app) => linksOpenWhereYouChoose(page, app, you))
  } finally {
    removed(you)
  }
})
