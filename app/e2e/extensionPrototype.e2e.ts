import { expect, test } from "@playwright/test"
import { extensionPrototype } from "./extensionPrototype.ts"
import { fakeClaude, inWindow, profile, removed } from "./mozaic.ts"

for (const ending of ["Build it", "Drop it"] as const) {
  test(`Extension prototype: it opens its panel, rail app and Inbox line, and ${ending} closes all three and tells your agent`, async () => {
    const prompts: string[] = []
    const claude = await fakeClaude((asked) => {
      prompts.push(asked.prompt)
      return { text: "Understood." }
    })
    const you = profile("ext-prototype", { api: claude.url })
    try {
      const file = await inWindow(you, (page) => extensionPrototype(page, you, ending, process.env.SHOTS))
      const wanted =
        ending === "Build it"
          ? `Build it: the prototype in ${file} is approved.`
          : `I dropped the prototype in ${file}. Don't build it.`
      await expect.poll(() => prompts.join("\n"), { timeout: 30_000 }).toContain(wanted)
    } finally {
      removed(you)
      await claude.close()
    }
  })
}
