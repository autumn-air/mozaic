import { test } from "@playwright/test"
import { graphShapes } from "./graphShapes.ts"
import { inWindow, profile, removed } from "./mozaic.ts"

test("Graph: nodes take Mermaid's shapes, arrows carry chips and arrowheads at either end, and chips cover no node", async () => {
  const you = profile("graph-shapes")
  try {
    await inWindow(you, (page) => graphShapes(page, you))
  } finally {
    removed(you)
  }
})
