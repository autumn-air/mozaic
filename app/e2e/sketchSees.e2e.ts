import { test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"
import { sketchSeesFromAnotherWorkspace, sketchSeesItsPanel } from "./sketchSees.ts"

test("Sketch sees: the agent is given a picture of its panel at the panel's width and at a sidebar's, and the panel is as it was", async () => {
  const you = profile("sketch-sees")
  try {
    await inWindow(you, (page) => sketchSeesItsPanel(page, you))
  } finally {
    removed(you)
  }
})

test("Sketch sees: a sketch in another workspace is pictured, by its path or its panel's bare id, and an unknown panel says where to look", async () => {
  const you = profile("sketch-sees-away")
  try {
    await inWindow(you, (page) => sketchSeesFromAnotherWorkspace(page, you))
  } finally {
    removed(you)
  }
})
