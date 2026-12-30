import fs from "node:fs"
import path from "node:path"
import { test } from "@playwright/test"
import { agentPanels } from "./agentPanels.ts"
import { inWindow, type Profile, profile, removed } from "./mozaic.ts"

const fakeJudge = (you: Profile) => {
  const bin = path.join(you.root, "bin", "claude")
  fs.rmSync(bin, { force: true })
  fs.writeFileSync(
    bin,
    `#!/bin/sh\ncat > /dev/null\necho '{"is_error":false,"structured_output":{"level":"changes"}}'\n`,
    { mode: 0o755 },
  )
}

test("Agent-made panels: on Always ask, the first press of a button an agent drew asks", async () => {
  const you = profile("agent-panels")
  fakeJudge(you)
  fs.writeFileSync(path.join(you.config, "settings.toml"), '[extensions."mozaic:agent"]\nauto-mode = "always-ask"\n')
  try {
    await inWindow(you, (page) => agentPanels(page, you, process.env.SHOTS))
  } finally {
    removed(you)
  }
})
