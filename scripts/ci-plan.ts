import { spawnSync } from "node:child_process"
import { checksFor } from "./ciPlan.ts"

const changedSince = (base: string): readonly string[] | null => {
  const diff = spawnSync("git", ["diff", "--name-only", "--no-renames", "-z", base, "HEAD"], { encoding: "utf8" })
  return diff.status === 0 ? diff.stdout.split("\0").filter(Boolean) : null
}

const base = process.argv[2] ?? ""
const { rust, window } = checksFor(base ? changedSince(base) : null)
console.log(`rust=${rust}\nwindow=${window}`)
