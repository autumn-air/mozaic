import fs from "node:fs"
import path from "node:path"
import { test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"
import { queueFillsAPanel, seededQueue } from "./queue.ts"

test("Queue: opened as a panel, the board fills it and a card's page takes turns with it", async () => {
  const you = profile("queue-panel")
  try {
    seededQueue(you)
    await inWindow(you, (page) => queueFillsAPanel(page, process.env.QUEUE_SHOTS))
  } finally {
    removed(you)
  }
})

test("Queue: in a panel 860 points wide or more, a card's page sits beside the board", async () => {
  const you = profile("queue-wide")
  try {
    seededQueue(you)
    fs.writeFileSync(path.join(you.config, "settings.toml"), '[extensions."mozaic:canvas"]\npanel-width = 1000\n')
    await inWindow(you, (page) => queueFillsAPanel(page, process.env.QUEUE_SHOTS, true))
  } finally {
    removed(you)
  }
})
