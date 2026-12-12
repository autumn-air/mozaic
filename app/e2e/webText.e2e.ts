import { test } from "@playwright/test"
import { openWebPanel, served } from "./drags.ts"
import { inWindow, profile, removed } from "./mozaic.ts"
import { textSizeZoomsThePageOnly } from "./webText.ts"

test("Web text: ⌘+ on a focused web page zooms that page and not the window", async () => {
  const { server, origin } = await served()
  const you = profile("webtext")
  try {
    await inWindow(you, async (page) => {
      await openWebPanel(page, origin)
      await textSizeZoomsThePageOnly(page)
    })
  } finally {
    server.close()
    removed(you)
  }
})
