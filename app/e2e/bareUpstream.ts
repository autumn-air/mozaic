import { execFileSync } from "node:child_process"
import fs from "node:fs"
import os from "node:os"
import path from "node:path"

const git = (args: readonly string[]) =>
  execFileSync("git", ["-c", "user.name=Mozaic E2E", "-c", "user.email=e2e@localhost", ...args], { stdio: "ignore" })

const hasMain = (bare: string) => {
  try {
    git(["-C", bare, "show-ref", "--verify", "--quiet", "refs/heads/main"])
    return true
  } catch {
    return false
  }
}

const withMain = (bare: string) => {
  if (hasMain(bare)) return
  git(["-C", bare, "branch", "main", "HEAD"])
  git(["-C", bare, "symbolic-ref", "HEAD", "refs/heads/main"])
}

export const bareUpstreamOf = (repo: string) => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "mz-upstream-"))
  const bare = path.join(root, "mozaic.git")
  git(["clone", "--quiet", "--bare", "--depth", "1", `file://${repo}`, bare])
  withMain(bare)
  const ship = (file: string, edit: (text: string) => string, message: string) => {
    const work = path.join(root, "work")
    git(["clone", "--quiet", `file://${bare}`, work])
    const changed = path.join(work, file)
    fs.writeFileSync(changed, edit(fs.readFileSync(changed, "utf8")))
    git(["-C", work, "commit", "--quiet", "--all", "--message", message])
    git(["-C", work, "push", "--quiet", "origin", "HEAD:main"])
    fs.rmSync(work, { recursive: true, force: true })
  }
  return { root, url: `file://${bare}`, ship }
}
