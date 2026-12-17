import { test } from "@playwright/test"
import { rightClickANewShape } from "./diagramRightClick.ts"
import { inWindow, profile, removed } from "./mozaic.ts"

test("Diagram: right-click empty canvas, a shape, or a diagram's name to add a shape, and start a Diagram when there is none", async () => {
  const you = profile("diagramright")
  try {
    await inWindow(you, (page) => rightClickANewShape(page, you, process.env.SHOTS))
  } finally {
    removed(you)
  }
})
