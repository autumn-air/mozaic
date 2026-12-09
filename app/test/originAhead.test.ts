import { spawnSync } from "node:child_process"
import { mkdtempSync, rmSync, writeFileSync } from "node:fs"
import os from "node:os"
import path from "node:path"
import { afterEach, beforeEach, describe, expect, it } from "vitest"
import { describeAhead, type OriginSay, readAhead, START, watchOrigin } from "../../scripts/originAhead.ts"

let base: string
let origin: string
let checkout: string
let elsewhere: string

const cleanEnv = () => Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.startsWith("GIT_")))

const git = (cwd: string, ...args: string[]) => {
  const ran = spawnSync("git", args, { cwd, encoding: "utf8", env: cleanEnv() })
  if (ran.status !== 0) throw new Error(`git ${args.join(" ")}: ${ran.stderr}`)
  return ran.stdout.trim()
}

const commitIn = (folder: string, name: string, subject: string) => {
  writeFileSync(path.join(folder, name), subject)
  git(folder, "add", name)
  git(folder, "-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", "commit", "-m", subject)
}

const recorder = () => {
  const lines: string[] = []
  const say: OriginSay = {
    behind: (title) => lines.push(`behind: ${title}`),
    caughtUp: () => lines.push("caught up"),
    log: (line) => lines.push(`log: ${line}`),
  }
  return { lines, say }
}

beforeEach(() => {
  base = mkdtempSync(path.join(os.tmpdir(), "mozaic-origin-"))
  origin = path.join(base, "origin.git")
  checkout = path.join(base, "checkout")
  elsewhere = path.join(base, "elsewhere")
  git(base, "init", "--bare", "--initial-branch=main", origin)
  git(base, "clone", "--quiet", origin, checkout)
  git(checkout, "checkout", "-B", "main")
  commitIn(checkout, "a", "first")
  git(checkout, "push", "--quiet", "origin", "main")
  git(base, "clone", "--quiet", origin, elsewhere)
})

afterEach(() => {
  rmSync(base, { recursive: true, force: true })
})

describe("telling you GitHub is ahead", () => {
  it("says nothing while main has everything origin has", () => {
    const { lines, say } = recorder()
    const ahead = readAhead(checkout, "main")
    expect(ahead).toEqual([])
    expect(watchOrigin(START, ahead, "main", say)).toEqual({ reported: null, failing: false })
    expect(lines).toEqual([])
  })

  it("raises once for new commits on origin and again only for a new set", () => {
    const { lines, say } = recorder()
    commitIn(elsewhere, "b", "Merge pull request #1 from bo-french/panels")
    commitIn(elsewhere, "c", "Second")
    git(elsewhere, "push", "--quiet", "origin", "main")

    let watch = watchOrigin(START, readAhead(checkout, "main"), "main", say)
    watch = watchOrigin(watch, readAhead(checkout, "main"), "main", say)
    expect(lines).toEqual([
      "behind: GitHub has 2 commits main doesn't: Second; Merge pull request #1 from bo-french/panels",
    ])

    commitIn(elsewhere, "d", "Third")
    git(elsewhere, "push", "--quiet", "origin", "main")
    watchOrigin(watch, readAhead(checkout, "main"), "main", say)
    expect(lines).toHaveLength(2)
    expect(lines[1]).toContain("3 commits main doesn't: Third; Second and 1 more")
  })

  it("clears once main contains them", () => {
    const { lines, say } = recorder()
    commitIn(elsewhere, "b", "Merge pull request #1")
    git(elsewhere, "push", "--quiet", "origin", "main")
    const watch = watchOrigin(START, readAhead(checkout, "main"), "main", say)

    git(checkout, "merge", "--quiet", "--ff-only", "origin/main")
    const after = watchOrigin(watch, readAhead(checkout, "main"), "main", say)
    expect(lines).toEqual(["behind: GitHub has 1 commit main doesn't: Merge pull request #1", "caught up"])
    expect(after).toEqual({ reported: null, failing: false })
  })

  it("skips a failed fetch quietly, logs it once, and recovers", () => {
    const { lines, say } = recorder()
    git(checkout, "remote", "set-url", "origin", path.join(base, "missing.git"))
    const ahead = readAhead(checkout, "main")
    expect(ahead).toBeNull()

    let watch = watchOrigin(START, ahead, "main", say)
    watch = watchOrigin(watch, readAhead(checkout, "main"), "main", say)
    expect(lines).toEqual(["log: couldn't fetch origin; trying again later"])
    expect(watch).toEqual({ reported: null, failing: true })

    git(checkout, "remote", "set-url", "origin", origin)
    expect(watchOrigin(watch, readAhead(checkout, "main"), "main", say)).toEqual({ reported: null, failing: false })
  })

  it("keeps what it reported across a failed fetch", () => {
    const { lines, say } = recorder()
    commitIn(elsewhere, "b", "Merge pull request #1")
    git(elsewhere, "push", "--quiet", "origin", "main")
    const watch = watchOrigin(START, readAhead(checkout, "main"), "main", say)
    const failed = watchOrigin(watch, null, "main", say)
    watchOrigin(failed, readAhead(checkout, "main"), "main", say)
    expect(lines.filter((line) => line.startsWith("behind"))).toHaveLength(1)
  })

  it("shortens long subjects", () => {
    const long = "x".repeat(100)
    expect(describeAhead([{ sha: "1", subject: long }], "main")).toBe(
      `GitHub has 1 commit main doesn't: ${"x".repeat(59)}…`,
    )
  })
})
