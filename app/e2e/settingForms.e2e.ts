import { test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"
import { settingForms } from "./settingForms.ts"

test("Settings: a choice its extension lists is a dropdown, or a combobox when open, a whole number a stepper within its range, a list chips with + Add, a path its recent ones, name = value lines a table, and a font a list of fonts", async () => {
  const you = profile("forms")
  try {
    await inWindow(you, (page) => settingForms(page))
  } finally {
    removed(you)
  }
})
