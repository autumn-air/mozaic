import { test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"
import { sketchSeesItsPanel } from "./sketchSees.ts"

test("Sketch sees: the agent is given a picture of its panel at the panel's width and at a sidebar's, and the panel is as it was", async () => {
  const you = profile("sketch-sees")
  try {
    await inWindow(you, (page) => sketchSeesItsPanel(page, you))
  } finally {
    removed(you)
  }
})
