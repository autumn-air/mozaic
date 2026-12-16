import { test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"
import { openingPanelsFlow } from "./openingPanels.ts"

test("A definition peeks over its panel, Esc closes it, and ⌘⌥-click opens it beside", async () => {
  const you = profile("opening")
  try {
    await inWindow(you, (page) => openingPanelsFlow(page, you, process.env.OPENING_PANELS_SHOTS))
  } finally {
    removed(you)
  }
})
