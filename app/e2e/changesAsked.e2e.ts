import { test } from "@playwright/test"
import { changesAsked, changesAskedFixture, repliesDrafted } from "./changesAsked.ts"
import { inWindow, profile } from "./mozaic.ts"

test("Changes asked: a review asking for changes shows on the row, the amber step, and in the Inbox, and each comment's drafted reply is posted or skipped by you", async () => {
  const fixture = await changesAskedFixture()
  const you = profile("asked", fixture.options)
  try {
    await inWindow(you, async (page) => {
      await changesAsked(page, you)
      await repliesDrafted(page, you)
    })
  } finally {
    await fixture.cleanup(you)
  }
})
