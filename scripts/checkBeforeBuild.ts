import { existsSync, readFileSync } from "node:fs"
import { runsBuildOrTest, targetDirOf, worktreeRoot } from "./loopPlan.ts"
import { buildEnv, changedTargets, checksFor, runCheck } from "./loopRun.ts"

const DEADLINE_MS = 110_000

type HookInput = {
  readonly cwd?: string
  readonly tool_input?: { readonly command?: string }
}

const decide = (input: HookInput): string | null => {
  const command = input.tool_input?.command ?? ""
  if (!runsBuildOrTest(command)) return null
  const root = worktreeRoot(input.cwd ?? "", command, existsSync)
  if (root === null) return null
  const targetDir = targetDirOf(root)
  if (!existsSync(targetDir)) return null
  const targets = changedTargets(root)
  if (targets === null || targets.length === 0) return null
  const env = buildEnv(targetDir)
  const started = Date.now()
  for (const target of targets) {
    for (const check of checksFor(target)) {
      const remaining = DEADLINE_MS - (Date.now() - started)
      if (remaining <= 0) return null
      const { failure } = runCheck(root, env, check, remaining)
      if (failure)
        return `Check failed for ${target.folder} (${failure.label}), so the build was not started:\n${failure.errors}`
    }
  }
  return null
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
