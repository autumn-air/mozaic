import { test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"
import { pickAgain } from "./pickAgain.ts"

test("Pick again: clicking or pressing Space on the picked answer of a one-choice question clears it", async () => {
  const you = profile("pa")
  try {
    await inWindow(you, (page) => pickAgain(page, you))
  } finally {
    removed(you)
  }
})
