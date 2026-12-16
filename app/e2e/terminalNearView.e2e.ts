import { test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"
import { terminalNearView } from "./terminalNearView.ts"

test("New terminal: after panning away, a new terminal lands inside the part of the canvas you are looking at", async () => {
  const you = profile("terminal-near-view")
  try {
    await inWindow(you, (page) => terminalNearView(page))
  } finally {
    removed(you)
  }
})
