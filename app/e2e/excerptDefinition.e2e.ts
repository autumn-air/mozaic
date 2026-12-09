import { test } from "@playwright/test"
import { excerptDefinition } from "./excerptDefinition.ts"
import { inWindow, profile, removed } from "./mozaic.ts"

test("Go to definition keeps a file panel's excerpt or whole-file view", async () => {
  const you = profile("excdef")
  try {
    await inWindow(you, (page) => excerptDefinition(page, you))
  } finally {
    removed(you)
  }
})
