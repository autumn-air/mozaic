import { test } from "@playwright/test"
import { openWebPanel, panningEndsWithoutARelease, resizingEndsWithoutARelease, served } from "./drags.ts"
import { inWindow, profile, removed } from "./mozaic.ts"

test("Drags: panning and resizing a height end when a release goes unseen outside a panel", async () => {
  const { server, origin } = await served()
  const you = profile("drags")
  try {
    await inWindow(you, async (page) => {
      await openWebPanel(page, origin)
      await panningEndsWithoutARelease(page, "panel")
      await resizingEndsWithoutARelease(page, "outside")
    })
  } finally {
    server.close()
    removed(you)
  }
})

test("Drags: panning and resizing a height end when a release goes unseen over a web page", async () => {
  const { server, origin } = await served()
  const you = profile("dragweb")
  try {
    await inWindow(you, async (page) => {
      await openWebPanel(page, origin)
      await panningEndsWithoutARelease(page, "page")
      await resizingEndsWithoutARelease(page, "page")
    })
  } finally {
    server.close()
    removed(you)
  }
})
