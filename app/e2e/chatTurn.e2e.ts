import { test } from "@playwright/test"
import { busyAnswers, busyTurn, manyTurns } from "./chatBusy.ts"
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

test("A busy turn: a helper once, the question and approval, a message you add, and the strip going to Done", async () => {
  const claude = await fakeClaude(busyAnswers)
  const you = profile("chat-busy", { api: claude.url })
  try {
    await inWindow(you, (page) => busyTurn(page, SHOTS, true))
  } finally {
    await claude.close()
    removed(you)
  }
})

test("The same busy turn as cards", async () => {
  const claude = await fakeClaude(busyAnswers)
  const you = profile("chat-busy-cards", { api: claude.url })
  withLayout(you, "cards")
  try {
    await inWindow(you, (page) => busyTurn(page, SHOTS, false))
  } finally {
    await claude.close()
    removed(you)
  }
})

test("Older turns fold to your bubble and Show reply, and a finished turn ends with how long it took", async () => {
  const claude = await fakeClaude(({ prompt }) => ({ text: `Answering ${prompt}` }))
  const you = profile("chat-folds", { api: claude.url })
  try {
    await inWindow(you, (page) => manyTurns(page, SHOTS))
  } finally {
    await claude.close()
    removed(you)
  }
})
