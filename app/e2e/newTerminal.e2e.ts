import { test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"
import { newTerminal } from "./newTerminal.ts"

test("New terminal: the button in an empty state opens a new terminal beside the panel", async () => {
  const you = profile("nt")
  try {
    await inWindow(you, (page) => newTerminal(page, you))
  } finally {
    removed(you)
  }
})
