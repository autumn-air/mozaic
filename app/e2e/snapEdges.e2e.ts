import { test } from "@playwright/test"
import { openWebPanel, served } from "./drags.ts"
import { inWindow, profile, removed } from "./mozaic.ts"
import { resizingSnapsToANeighbor } from "./snapEdges.ts"

test("Snapping: a resized panel's edge snaps to a neighbor's, with a guide, and ⌘ places it freely", async () => {
  const { server, origin } = await served()
  const you = profile("snaps")
  try {
    await inWindow(you, async (page) => {
      await openWebPanel(page, origin)
      await resizingSnapsToANeighbor(page)
    })
  } finally {
    server.close()
    removed(you)
  }
})
