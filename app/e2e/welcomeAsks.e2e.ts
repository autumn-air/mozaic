import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"
import { welcomeAsks } from "./welcomeAsks.ts"

test("Welcome: the first settings are asked inside the steps that explain them, and a ready prompt waits to be sent to your agent", async () => {
  const you = profile("asks")
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "mz-first-project-"))
  try {
    await inWindow(you, (page) => welcomeAsks(page, you, folder, process.env.WELCOME_SHOTS))
  } finally {
    removed(you)
    fs.rmSync(folder, { recursive: true, force: true })
  }
})
