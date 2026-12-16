import { test } from "@playwright/test"
import { aDraggedCardStaysUnderThePointer } from "./boardDrag.ts"
import { inWindow, profile, removed } from "./mozaic.ts"

test("Board drag: a card dragged at a zoomed-out canvas stays under the pointer and drops in the target column", async () => {
  const you = profile("board-drag")
  try {
    await inWindow(you, (page) => aDraggedCardStaysUnderThePointer(page, you))
  } finally {
    removed(you)
  }
})
