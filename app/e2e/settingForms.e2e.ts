import { test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"
import { settingForms } from "./settingForms.ts"

test("Settings: a choice its extension lists is a dropdown, and a whole number a stepper within its range", async () => {
  const you = profile("forms")
  try {
    await inWindow(you, (page) => settingForms(page))
  } finally {
    removed(you)
  }
})
