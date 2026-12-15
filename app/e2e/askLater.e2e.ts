import { test } from "@playwright/test"
import { askLater, QUESTION } from "./askLater.ts"
import { fakeClaude, inWindow, profile, removed } from "./mozaic.ts"

test("Ask later: Claude carries on, the card and the Inbox row say so, and a pick reaches it as a message", async () => {
  const claude = await fakeClaude(({ prompt, toolResults }) => {
    if (prompt.includes("My answer to") && prompt.includes("SQLite")) return { text: "Told SQLite." }
    if (toolResults > 0) return { text: "Carrying on while you decide." }
    return {
      tool: "mcp__mozaic-act__agent_ask_later",
      input: {
        header: "Database",
        question: QUESTION,
        options: [
          { label: "Postgres", description: "A server to run" },
          { label: "SQLite", description: "One file" },
        ],
        multiSelect: false,
      },
    }
  })
  const you = profile("ask-later", { api: claude.url })
  try {
    await inWindow(you, (page) => askLater(page, process.env.SHOTS ?? "/tmp/mozaic-shots-ask-later"))
  } finally {
    await claude.close()
    removed(you)
  }
})
