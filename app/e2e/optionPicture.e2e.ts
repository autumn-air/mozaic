import { test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"
import { aCardPicksFromItsPicture } from "./optionPicture.ts"

test("Options: clicking a card's picture picks the card, and its corner button opens the picture", async () => {
  const you = profile("optpick")
  try {
    await inWindow(you, (page) => aCardPicksFromItsPicture(page, you))
  } finally {
    removed(you)
  }
})
