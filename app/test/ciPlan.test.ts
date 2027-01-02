import { spawnSync } from "node:child_process"
import { mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join, resolve } from "node:path"
import { afterEach, describe, expect, it } from "vitest"
import { checksFor } from "../../scripts/ciPlan.ts"

const cleanEnv = () => Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.startsWith("GIT_")))

const both = { rust: true, window: true }
const rust = { rust: true, window: false }
const window = { rust: false, window: true }
const neither = { rust: false, window: false }

describe("the checks a change needs in CI", () => {
  it.each([
    "crates/mozaicd/src/server.rs",
    "extensions/git/tests/show.rs",
    "extensions/git/Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    ".config/nextest.toml",
    "docs/extensions/blocks.md",
  ])("runs only the Rust jobs for %s", (file) => expect(checksFor([file])).toEqual(rust))

  it.each([
    "app/src/renderer/App.tsx",
    "app/test/ciPlan.test.ts",
    "scripts/deployPlan.ts",
    "bun.lock",
    "CHANGELOG.md",
    "README.md",
    "lefthook.yml",
    ".claude/settings.json",
  ])("runs only the window job for %s", (file) => expect(checksFor([file])).toEqual(window))

  it.each([
    "AGENTS.md",
    "LICENSE",
    "docs/why.md",
    "docs/images/window.png",
    ".claude/skills/review-pr/SKILL.md",
    ".github/ISSUE_TEMPLATE/bug.md",
  ])("runs neither for %s", (file) => expect(checksFor([file])).toEqual(neither))

  it.each([
    "wit/ui.wit",
    "app/src/generated/ui.ts",
    "app/test/fixtures/frame.json",
    "packages/wit-json/src/index.ts",
    "packages/wit-json/test/generated/shapes.ts",
    "crates/mozaic-witgen/tests/fixtures/shapes.json",
    "extensions/canvas/mozaic.toml",
    "crates/mozaic-log/src/lib.rs",
    "scripts/check-rust-fast",
    "scripts/agent/package-lock.json",
    ".github/workflows/checks.yml",
    "something/new.txt",
  ])("runs both for %s, which both read or nothing here knows", (file) => expect(checksFor([file])).toEqual(both))

  it("adds up what each file needs", () => {
    expect(checksFor(["AGENTS.md", "crates/mozaicd/src/server.rs", "app/src/renderer/App.tsx"])).toEqual(both)
    expect(checksFor(["AGENTS.md", "app/src/renderer/App.tsx"])).toEqual(window)
  })

  it("runs both when it can't tell what changed", () => {
    expect(checksFor(null)).toEqual(both)
    expect(checksFor([])).toEqual(both)
  })
})

describe("scripts/ci-plan", () => {
  const folders: string[] = []
  afterEach(() => {
    for (const folder of folders.splice(0)) rmSync(folder, { recursive: true, force: true })
  })

  const git = (folder: string, ...args: readonly string[]) =>
    spawnSync("git", ["-c", "user.name=t", "-c", "user.email=t@t", "-C", folder, ...args], {
      encoding: "utf8",
      env: cleanEnv(),
    })

  const changed = (file: string) => {
    const folder = mkdtempSync(join(tmpdir(), "ci-plan-"))
    folders.push(folder)
    git(folder, "init", "-q")
    git(folder, "commit", "-q", "--allow-empty", "-m", "base")
    const base = git(folder, "rev-parse", "HEAD").stdout.trim()
    writeFileSync(join(folder, file), "x")
    git(folder, "add", "-A")
    git(folder, "commit", "-q", "-m", "change")
    return { folder, base }
  }

  const plan = (folder: string, base: string) =>
    spawnSync(resolve(import.meta.dirname, "../../scripts/ci-plan"), [base], {
      cwd: folder,
      encoding: "utf8",
      env: cleanEnv(),
    }).stdout

  it("prints an output for each half from the files that changed since the base", () => {
    const { folder, base } = changed("AGENTS.md")
    expect(plan(folder, base)).toBe("rust=false\nwindow=false\n")
  })

  it("runs both when git doesn't have the base", () => {
    const { folder } = changed("AGENTS.md")
    expect(plan(folder, "0".repeat(40))).toBe("rust=true\nwindow=true\n")
  })
})
