import { test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"
import { seePanelPicturesAny } from "./seePanel.ts"

test("See panel: the agent is given a picture of a panel and of a sidebar app at the width asked, and the window is as it was", async () => {
  const you = profile("see-panel")
  try {
    await inWindow(you, (page) => seePanelPicturesAny(page, you))
  } finally {
    removed(you)
  }
})
