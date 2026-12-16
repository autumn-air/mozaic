import { test } from "@playwright/test"
import { inboxPan } from "./inboxPan.ts"
import { fakeClaude, inWindow, profile, removed } from "./mozaic.ts"

test("Inbox pan: opening a line moves the canvas until its panel is in view, in this workspace or after a switch", async () => {
  const claude = await fakeClaude(() => ({ text: "Thanks, I have your picks." }))
  const you = profile("inbox-pan", { api: claude.url })
  try {
    await inWindow(you, (page) => inboxPan(page, you, process.env.INBOX_PAN_SHOTS))
  } finally {
    removed(you)
    await claude.close()
  }
})
