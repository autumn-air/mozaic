import { expect, test } from "@playwright/test"
import { EDITED, editDraft } from "./editDraft.ts"
import { fakeClaude, inWindow, profile, removed } from "./mozaic.ts"

test("Edit draft: a review's draft comment is text until you click it, becomes a box, and Send my picks sends your wording marked (edited)", async () => {
  const prompts: string[] = []
  const claude = await fakeClaude((asked) => {
    prompts.push(asked.prompt)
    return { text: "Thanks, I have your picks." }
  })
  const you = profile("edit-draft", { api: claude.url })
  try {
    await inWindow(you, (page) => editDraft(page, you, process.env.SHOTS))
    await expect.poll(() => prompts.join("\n"), { timeout: 30_000 }).toContain(`(edited): “${EDITED}”`)
  } finally {
    removed(you)
    await claude.close()
  }
})
