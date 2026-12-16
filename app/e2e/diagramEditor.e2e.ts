import { test } from "@playwright/test"
import { editADiagram } from "./diagramEditor.ts"
import { inWindow, profile, removed } from "./mozaic.ts"

test("Diagram: a shape's bar and dots add a shape, draw an arrow, relabel by double-click, reshape, and delete with the key and the bar", async () => {
  const you = profile("diagramed")
  try {
    await inWindow(you, (page) => editADiagram(page, you, process.env.SHOTS))
  } finally {
    removed(you)
  }
})
