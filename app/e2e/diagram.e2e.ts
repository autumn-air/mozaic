import { test } from "@playwright/test"
import { diagramOnCanvas } from "./diagram.ts"
import { inWindow, profile, removed } from "./mozaic.ts"

test("Diagram: your agent's diagram sits on the canvas with no panel around it, a shape moves alone, its name moves it all and renames, and New panel doesn't offer one", async () => {
  const you = profile("diagram")
  try {
    await inWindow(you, (page) => diagramOnCanvas(page, you, process.env.SHOTS))
  } finally {
    removed(you)
  }
})
