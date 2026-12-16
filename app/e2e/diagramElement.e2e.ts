import { test } from "@playwright/test"
import { diagramElementGoesToTheAgent } from "./diagramElement.ts"
import { inWindow, profile, removed } from "./mozaic.ts"

test("Diagram: Copy as context on a shape or an arrow names that element, and on the diagram's name names the whole diagram", async () => {
  const you = profile("diagramel")
  try {
    await inWindow(you, (page, app) => diagramElementGoesToTheAgent(page, app, you))
  } finally {
    removed(you)
  }
})
