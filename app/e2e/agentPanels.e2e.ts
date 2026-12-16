import { test } from "@playwright/test"
import { agentPanels } from "./agentPanels.ts"
import { inWindow, profile, removed } from "./mozaic.ts"

test("Agent-made panels: the first press of a button an agent drew asks", async () => {
  const you = profile("agent-panels")
  try {
    await inWindow(you, (page) => agentPanels(page, you, process.env.SHOTS))
  } finally {
    removed(you)
  }
})
