import { test } from "@playwright/test"
import { errorNotice } from "./errorNotice.ts"
import { inWindow, profile, removed } from "./mozaic.ts"

test("Error notice: a failed button shows a box next to it with a plain line and Details, Copy works, the Inbox keeps a line, and Try again clears both", async () => {
  const you = profile("error-notice")
  try {
    await inWindow(you, (page) => errorNotice(page, you, process.env.ERROR_SHOTS))
  } finally {
    removed(you)
  }
})
