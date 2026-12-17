import fs from "node:fs"
import path from "node:path"
import { test } from "@playwright/test"
import { excerptAtOnce } from "./excerptAtOnce.ts"
import { inWindow, profile, removed } from "./mozaic.ts"

test("A panel opened at a line shows its excerpt at once", async () => {
  const you = profile("excnow")
  fs.writeFileSync(
    path.join(you.config, "settings.toml"),
    '[extensions."mozaic:file"]\ncode-from-claude = "just-the-excerpt"\n',
  )
  try {
    await inWindow(you, (page) => excerptAtOnce(page, you))
  } finally {
    removed(you)
  }
})
