import { test } from "@playwright/test"
import { ANSWER, claudeTerminal, NOTE } from "./claudeTerminal.ts"
import { fakeClaude, inWindow, profile, removed } from "./mozaic.ts"

test("Sending with no Claude open starts one beside the terminal and gives it the note", async () => {
  const claude = await fakeClaude(({ prompt }) => ({ text: prompt.includes(NOTE) ? ANSWER : "Which note?" }))
  const you = profile("claude-terminal", { api: claude.url })
  try {
    await inWindow(you, (page) => claudeTerminal(page, you, process.env.SHOTS ?? "/tmp/mozaic-shots-claude-terminal"))
  } finally {
    await claude.close()
    removed(you)
  }
})
