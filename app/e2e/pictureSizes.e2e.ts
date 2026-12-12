import { test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"
import { picturesDrawAtTheSizeTheyAppeared } from "./pictureSizes.ts"

test("Pictures: a picture draws at the size it appeared, no taller than its panel, and a click shows it whole", async () => {
  const you = profile("picsize")
  try {
    await inWindow(you, (page) => picturesDrawAtTheSizeTheyAppeared(page, you))
  } finally {
    removed(you)
  }
})
