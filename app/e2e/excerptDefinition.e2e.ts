import fs from "node:fs"
import path from "node:path"
import { test } from "@playwright/test"
import { excerptDefinition } from "./excerptDefinition.ts"
import { inWindow, profile, removed } from "./mozaic.ts"

test("Go to definition keeps a file panel's excerpt or whole-file view", async () => {
  const you = profile("excdef")
  fs.writeFileSync(
    path.join(you.config, "settings.toml"),
    '[extensions."mozaic:file"]\ncode-from-claude = "just-the-excerpt"\n',
  )
  try {
    await inWindow(you, (page) => excerptDefinition(page, you))
  } finally {
    removed(you)
  }
})
