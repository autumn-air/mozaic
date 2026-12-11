import { test } from "@playwright/test"
import { formInputs } from "./formInputs.ts"
import { inWindow, profile, removed } from "./mozaic.ts"

test("Forms: an extension's form draws a number as a stepper, a toggle as a switch, a path with Choose…, and a combo as a combobox, and sends what they hold", async () => {
  const you = profile("forminp")
  try {
    await inWindow(you, (page) => formInputs(page, you))
  } finally {
    removed(you)
  }
})
