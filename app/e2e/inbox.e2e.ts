import { test } from "@playwright/test"
import { inboxRows } from "./inbox.ts"
import { inWindow, profile, removed } from "./mozaic.ts"

test("Inbox: a row opens what it is about, whether a panel, the Tune-ups page, or Claude usage, and a closed panel leaves the row", async () => {
  const you = profile("inbox-rows")
  try {
    await inWindow(you, (page) => inboxRows(page, you, process.env.INBOX_SHOTS))
  } finally {
    removed(you)
  }
})
