import { test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"
import { textRoles } from "./textRoles.ts"

test("Text roles: titles, sections, Markdown's headings, and facts draw on the 18 / 15 / 13 / 12 ramp", async () => {
  const you = profile("roles")
  try {
    await inWindow(you, (page) => textRoles(page, you))
  } finally {
    removed(you)
  }
})
