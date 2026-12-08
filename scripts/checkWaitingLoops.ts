import { existsSync, readFileSync } from "node:fs"
import { worktreeRoot } from "./loopPlan.ts"
import { REFUSAL, waitsInALoop } from "./waitingLoops.ts"

type HookInput = {
  readonly cwd?: string
  readonly tool_input?: { readonly command?: string }
}

const decide = (input: HookInput): string | null => {
  const command = input.tool_input?.command ?? ""
  if (!waitsInALoop(command)) return null
  if (worktreeRoot(input.cwd ?? "", command, existsSync) === null) return null
  return REFUSAL
}

try {
  const blocked = decide(JSON.parse(readFileSync(0, "utf8")) as HookInput)
  if (blocked !== null) {
    process.stderr.write(`${blocked}\n`)
    process.exit(2)
  }
} catch {
  process.exit(0)
}
