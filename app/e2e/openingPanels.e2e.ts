import { test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"
import { openingPanelsFlow, peekStaysInItsWorkspaceFlow } from "./openingPanels.ts"

test("A definition peeks over its panel, Esc closes it, and ⌘⌥-click opens it beside", async () => {
  const you = profile("opening")
  try {
    await inWindow(you, (page) => openingPanelsFlow(page, you, process.env.OPENING_PANELS_SHOTS))
  } finally {
    removed(you)
  }
})

test("A peek hides when you switch workspace, never shows over another one, and returns with you", async () => {
  const you = profile("peek-switch")
  try {
    await inWindow(you, (page) => peekStaysInItsWorkspaceFlow(page, you, process.env.OPENING_PANELS_SHOTS))
  } finally {
    removed(you)
  }
})
