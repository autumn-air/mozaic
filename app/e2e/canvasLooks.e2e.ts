import { test } from "@playwright/test"
import { dotsFollowAPan, pageFillsItsPanelZoomedOut } from "./canvasLooks.ts"
import { openWebPanel, served } from "./drags.ts"
import { inWindow, profile, removed } from "./mozaic.ts"

test("Canvas looks: the dots follow a pan, and a web page fills its panel when zoomed out", async () => {
  const { server, origin } = await served()
  const you = profile("looks")
  try {
    await inWindow(you, async (page) => {
      await openWebPanel(page, origin)
      await pageFillsItsPanelZoomedOut(page)
      await dotsFollowAPan(page)
    })
  } finally {
    server.close()
    removed(you)
  }
})
