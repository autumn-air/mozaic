import { test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"
import { showMe, whatsNewOpensIt } from "./showMe.ts"

test("Show me: a line of What it adds asks your agent out of sight, opens the answer beside Extensions, keeps it for a second press, and asks again on request; What's new says Open it", async () => {
  const you = profile("show-me")
  try {
    await inWindow(you, async (page) => {
      await showMe(page, you)
      await whatsNewOpensIt(page)
    })
  } finally {
    removed(you)
  }
})
