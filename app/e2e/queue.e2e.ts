import { test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"
import { queueBoardTakesYourOrder, seededQueue } from "./queue.ts"

test("Queue: the board draws, a drag in Up next sets your order, a drop into Building is refused, and a card opens its page", async () => {
  const you = profile("queue-board")
  try {
    seededQueue(you)
    await inWindow(you, (page) => queueBoardTakesYourOrder(page, process.env.QUEUE_SHOTS))
  } finally {
    removed(you)
  }
})
