import { test } from "@playwright/test"
import { changesAsked, changesAskedFixture } from "./changesAsked.ts"
import { inWindow, profile } from "./mozaic.ts"

test("Changes asked: a review asking for changes shows on the row, the amber step, and in the Inbox", async () => {
  const fixture = await changesAskedFixture()
  const you = profile("asked", fixture.options)
  try {
    await inWindow(you, (page) => changesAsked(page, you))
  } finally {
    await fixture.cleanup(you)
  }
})
