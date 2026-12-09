import { test } from "@playwright/test"
import { confirmOverMenu, layerOrder } from "./layerOrder.ts"
import { inWindow, profile, removed } from "./mozaic.ts"

test("Layers: ⌘P opens over the Inbox, Escape closes the top one, and focus returns to the opener", async () => {
  const you = profile("layer-order")
  try {
    await inWindow(you, (page) => layerOrder(page))
  } finally {
    removed(you)
  }
})

test("Layers: a confirm opened from a menu is on top, and Escape cancels it", async () => {
  const you = profile("layer-confirm")
  try {
    await inWindow(you, (page) => confirmOverMenu(page, you))
  } finally {
    removed(you)
  }
})
