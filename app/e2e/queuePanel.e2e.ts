import { test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"
import { queueFillsAPanel, seededQueue } from "./queue.ts"

test("Queue: opened as a panel, the board fills it and a card's page sits beside it", async () => {
  const you = profile("queue-panel")
  try {
    seededQueue(you)
    await inWindow(you, (page) => queueFillsAPanel(page, process.env.QUEUE_SHOTS))
  } finally {
    removed(you)
  }
})
