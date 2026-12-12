import { test } from "@playwright/test"
import { inboxLooks } from "./inboxLooks.ts"
import { inWindow, profile, removed } from "./mozaic.ts"

test("Inbox looks: pictures of the rows' tone, a long approval, and a closed panel's options", async () => {
  const you = profile("inbox-look")
  try {
    await inWindow(you, (page) => inboxLooks(page, you, process.env.INBOX_SHOTS ?? "/tmp/mozaic-shots-inbox/options"))
  } finally {
    removed(you)
  }
})
