import { test } from "@playwright/test"
import { layerOrder } from "./layerOrder.ts"
import { inWindow, profile, removed } from "./mozaic.ts"

test("Layers: ⌘P opens over the Inbox, Escape closes the top one, and focus returns to the opener", async () => {
  const you = profile("layer-order")
  try {
    await inWindow(you, (page) => layerOrder(page))
  } finally {
    removed(you)
  }
})
