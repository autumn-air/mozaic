import { test } from "@playwright/test"
import { askedInline, inlineAnswers } from "./askInline.ts"
import { withLayout } from "./chatTurn.ts"
import { fakeClaude, inWindow, profile, removed } from "./mozaic.ts"

const SHOTS = process.env.SHOTS ?? "/tmp/mozaic-shots-ask-inline"

for (const layout of ["chat", "cards"] as const) {
  test(`A question asked later stays where it was asked in ${layout}, and the strip's pointer scrolls to it`, async () => {
    const claude = await fakeClaude(inlineAnswers)
    const you = profile(`ask-inline-${layout}`, { api: claude.url })
    withLayout(you, layout)
    try {
      await inWindow(you, (page) => askedInline(page, `${SHOTS}/${layout}`, layout === "chat"))
    } finally {
      await claude.close()
      removed(you)
    }
  })
}
