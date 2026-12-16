import { test } from "@playwright/test"
import { fakeClaude, inWindow, profile, removed } from "./mozaic.ts"
import { sketchInbox } from "./sketchInbox.ts"

test("Sketch inbox: a prototype's questions wait in the Inbox and go once you focus the sketch, and other lines stay", async () => {
  const claude = await fakeClaude(() => ({ text: "Thanks, I have your picks." }))
  const you = profile("sketch-inbox", { api: claude.url })
  try {
    await inWindow(you, (page) => sketchInbox(page, you))
  } finally {
    removed(you)
    await claude.close()
  }
})
