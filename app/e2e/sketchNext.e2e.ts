import { test } from "@playwright/test"
import { fakeClaude, inWindow, profile, removed } from "./mozaic.ts"
import { sketchNext } from "./sketchNext.ts"

test("Sketch next: Next counts the option showing as the answer, its chip is ticked, and the review says it passed with Next", async () => {
  const claude = await fakeClaude(() => ({ text: "Thanks, I have your picks." }))
  const you = profile("sketch-next", { api: claude.url })
  try {
    await inWindow(you, (page) => sketchNext(page, you))
  } finally {
    removed(you)
    await claude.close()
  }
})
