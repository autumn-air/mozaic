import { test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"
import { panelNearOrigin } from "./panelNearOrigin.ts"

test("Claude's sketch: opens inside the part of the canvas you are looking at, beside its terminal when that is in view", async () => {
  const you = profile("panel-near-origin")
  try {
    await inWindow(you, (page) => panelNearOrigin(page, you, process.env.NEAR_ORIGIN_SHOTS))
  } finally {
    removed(you)
  }
})
