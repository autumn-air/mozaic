import fs from "node:fs"
import path from "node:path"
import type { Page } from "@playwright/test"
import { ELECTRON, inWindow, type Options, type Profile, profile, removed } from "./mozaic.ts"

type Steps = {
  readonly default: (page: Page, profile: Profile) => Promise<unknown>
  readonly options?: Options
}

const fail = (message: string, code: number) => {
  console.error(message)
  process.exit(code)
}

const [file] = process.argv.slice(2)
if (!file) fail("usage: scripts/window <steps.ts>", 2)
if (!fs.existsSync(ELECTRON))
  fail("there's no Electron in this checkout: run `node node_modules/electron/install.js` from its root", 1)

const steps: Steps = await import(path.resolve(file as string))
const you = profile("window", steps.options)

for (const signal of ["SIGINT", "SIGTERM", "SIGALRM"] as const)
  process.on(signal, () => {
    removed(you)
    process.exit(1)
  })

try {
  await inWindow(you, (page) => steps.default(page, you))
} finally {
  removed(you)
}
