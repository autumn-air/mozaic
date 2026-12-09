import { test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"
import { panelSizing } from "./panelSizing.ts"

test("Panel sizing: a new panel is exactly the size given when fixed, and a short file opens short when it fits its content", async () => {
  const you = profile("panel-size")
  try {
    await inWindow(you, (page) => panelSizing(page, you))
  } finally {
    removed(you)
  }
})
