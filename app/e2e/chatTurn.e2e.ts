import { test } from "@playwright/test"
import { asCards, asChat, claudeAnswers, withLayout } from "./chatTurn.ts"
import { fakeClaude, inWindow, profile, removed } from "./mozaic.ts"

const SHOTS = process.env.SHOTS ?? "/tmp/mozaic-shots-chat-turn"

test("A Claude turn is a chat by default: your bubble on the right, plain text, one quiet line for its work, no chapters", async () => {
  const claude = await fakeClaude(claudeAnswers)
  const you = profile("chat-turn", { api: claude.url })
  try {
    await inWindow(you, (page) => asChat(page, SHOTS))
  } finally {
    await claude.close()
    removed(you)
  }
})

test("Turn layout cards brings back the card, its header and its chapter", async () => {
  const claude = await fakeClaude(claudeAnswers)
  const you = profile("chat-turn-cards", { api: claude.url })
  withLayout(you, "cards")
  try {
    await inWindow(you, (page) => asCards(page, SHOTS))
  } finally {
    await claude.close()
    removed(you)
  }
})
