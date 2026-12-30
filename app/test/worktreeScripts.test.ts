import { execFileSync, spawnSync } from "node:child_process"
import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { afterEach, describe, expect, it } from "vitest"
import { bareUpstreamOf } from "../e2e/bareUpstream.ts"

for (const name of Object.keys(process.env)) if (name.startsWith("GIT_")) delete process.env[name]

const SCRIPTS = path.resolve(import.meta.dirname, "../../scripts")
const made: string[] = []
const slugs: string[] = []

const unique = (prefix: string) => `${prefix}-${process.pid}-${Math.random().toString(36).slice(2, 8)}`

const git = (cwd: string, ...args: string[]) =>
  execFileSync("git", ["-c", "user.name=T", "-c", "user.email=t@localhost", "-C", cwd, ...args], {
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
  }).trim()

const repo = () => {
  const dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), "mz-wt-test-")))
  made.push(dir)
  git(dir, "init", "--quiet", "-b", "main")
  fs.mkdirSync(path.join(dir, "node_modules/electron"), { recursive: true })
  fs.writeFileSync(path.join(dir, "node_modules/electron/package.json"), "{}")
  fs.writeFileSync(path.join(dir, "file.txt"), "one\n")
  git(dir, "add", "-f", ".")
  git(dir, "commit", "--quiet", "-m", "one")
  return dir
}

const sh = (script: string, cwd: string, env: Record<string, string> = {}) =>
  spawnSync("sh", ["-c", script], { cwd, encoding: "utf8", env: { PATH: process.env.PATH ?? "", ...env } })

const worktreeNew = (main: string, slug: string, args: string[] = []) => {
  slugs.push(slug)
  return spawnSync("sh", [path.join(SCRIPTS, "worktree"), "new", slug, ...args], {
    cwd: main,
    encoding: "utf8",
    env: {
      PATH: process.env.PATH ?? "",
      MOZAIC_BASE_TARGET: "/tmp/mozaic-test-no-base-target",
      MOZAIC_BASE_BUILT: "/tmp/mozaic-test-no-base-built",
    },
  })
}

afterEach(() => {
  for (const slug of slugs.splice(0)) {
    for (const dir of [`/tmp/mozaic-wt-${slug}`, `/tmp/mozaic-wt-${slug}-target`, `/tmp/mozaic-built-${slug}`])
      fs.rmSync(dir, { recursive: true, force: true })
  }
  for (const dir of made.splice(0)) fs.rmSync(dir, { recursive: true, force: true })
})

describe("the worktree environment", () => {
  const inferred = (cwd: string, env: Record<string, string> = {}) => {
    const out = sh(
      `. ${SCRIPTS}/worktree-env; echo "$MOZAIC_BUILT|$CARGO_TARGET_DIR|$MOZAIC_SDK|$MOZAIC_BUILD_PROFILE"`,
      cwd,
      env,
    )
    return out.stdout.trim().split("|")
  }

  const fakeWorktree = () => {
    const slug = unique("envtest")
    const dir = `/tmp/mozaic-wt-${slug}`
    fs.mkdirSync(path.join(dir, "app/src"), { recursive: true })
    fs.writeFileSync(path.join(dir, ".git"), "gitdir: nowhere\n")
    slugs.push(slug)
    return { slug, dir }
  }

  it("sets the four variables from a folder inside the worktree", () => {
    const { slug, dir } = fakeWorktree()
    for (const cwd of [dir, path.join(dir, "app/src")]) {
      expect(inferred(cwd)).toEqual([`/tmp/mozaic-built-${slug}`, `/tmp/mozaic-wt-${slug}-target`, dir, "quick"])
    }
  })

  it("lets explicit values win, one by one", () => {
    const { slug, dir } = fakeWorktree()
    expect(inferred(dir, { MOZAIC_BUILT: "/x/built", MOZAIC_BUILD_PROFILE: "release" })).toEqual([
      "/x/built",
      `/tmp/mozaic-wt-${slug}-target`,
      dir,
      "release",
    ])
  })

  it("sets nothing outside a worktree or in a folder that isn't a checkout", () => {
    expect(inferred(os.tmpdir())).toEqual(["", "", "", ""])
    const slug = unique("envtest")
    const dir = `/tmp/mozaic-wt-${slug}`
    fs.mkdirSync(dir)
    slugs.push(slug)
    expect(inferred(dir)).toEqual(["", "", "", ""])
  })

  it("is sourced by the scripts that build or run", () => {
    for (const name of ["heavy", "loop", "window", "test-changed", "flow"])
      expect(fs.readFileSync(path.join(SCRIPTS, name), "utf8"), name).toContain("worktree-env")
  })
})

describe("scripts/test-changed", () => {
  it("finds the changed packages when its checkout is reached through a link", () => {
    const real = repo()
    const bin = path.join(real, "bin")
    const manifest = path.join(real, "crates/one/Cargo.toml")
    const metadata = JSON.stringify({ packages: [{ name: "one", manifest_path: manifest }] })
    const program = (file: string, body: string) => {
      fs.mkdirSync(path.dirname(file), { recursive: true })
      fs.writeFileSync(file, `#!/bin/sh\n${body}\n`, { mode: 0o755 })
    }
    program(path.join(bin, "cargo"), `[ "$1" = metadata ] && echo '${metadata}' || echo "ran $*"`)
    for (const name of ["build-wasm", "fetch-agent"]) program(path.join(real, "scripts", name), "exit 0")
    for (const name of ["test-changed", "worktree-env"])
      fs.copyFileSync(path.join(SCRIPTS, name), path.join(real, "scripts", name))
    fs.mkdirSync(path.dirname(manifest), { recursive: true })
    fs.writeFileSync(manifest, "")
    git(real, "add", "-f", ".")
    git(real, "commit", "--quiet", "-m", "scripts")
    fs.writeFileSync(manifest, "changed")
    const link = `${real}-link`
    fs.symlinkSync(real, link)
    made.push(link)
    for (const cwd of [real, link]) {
      const ran = sh("scripts/test-changed main", cwd, { PWD: cwd, PATH: `${bin}:${process.env.PATH ?? ""}` })
      expect(ran.stdout, ran.stderr).toContain("Changed since main: one")
      expect(ran.stdout).toContain("rdeps(=one)")
    }
  })
})

describe("scripts/worktree new", () => {
  it("starts a new branch on main by default", () => {
    const main = repo()
    const slug = unique("newbranch")
    const result = worktreeNew(main, slug)
    expect(result.status, result.stderr).toBe(0)
    expect(git(`/tmp/mozaic-wt-${slug}`, "rev-parse", "--abbrev-ref", "HEAD")).toBe(slug)
    expect(result.stdout).toContain(`MOZAIC_BUILT=/tmp/mozaic-built-${slug}`)
  })

  it("reuses a branch that already exists", () => {
    const main = repo()
    const slug = unique("reuse")
    git(main, "branch", "feature")
    const result = worktreeNew(main, slug, ["feature"])
    expect(result.status, result.stderr).toBe(0)
    expect(git(`/tmp/mozaic-wt-${slug}`, "rev-parse", "--abbrev-ref", "HEAD")).toBe("feature")
  })

  it("starts a new branch at any commit with --at", () => {
    const main = repo()
    const first = git(main, "rev-parse", "HEAD")
    fs.writeFileSync(path.join(main, "file.txt"), "two\n")
    git(main, "commit", "--quiet", "-am", "two")
    const slug = unique("at")
    const result = worktreeNew(main, slug, ["--at", first])
    expect(result.status, result.stderr).toBe(0)
    expect(git(`/tmp/mozaic-wt-${slug}`, "rev-parse", "HEAD")).toBe(first)
    expect(git(`/tmp/mozaic-wt-${slug}`, "rev-parse", "--abbrev-ref", "HEAD")).toBe(slug)
  })

  it("refuses --at for a branch that exists", () => {
    const main = repo()
    git(main, "branch", "feature")
    const result = worktreeNew(main, unique("clash"), ["feature", "--at", "main"])
    expect(result.status).not.toBe(0)
    expect(result.stderr).toContain("already exists")
  })

  it("puts Electron's binary in the checkout from the main checkout", () => {
    const main = repo()
    fs.mkdirSync(path.join(main, "node_modules/electron/dist"), { recursive: true })
    fs.writeFileSync(path.join(main, "node_modules/electron/dist/Electron"), "binary")
    fs.writeFileSync(path.join(main, "node_modules/electron/path.txt"), "dist/Electron")
    const slug = unique("electron")
    const result = worktreeNew(main, slug)
    expect(result.status, result.stderr).toBe(0)
    const electron = `/tmp/mozaic-wt-${slug}/node_modules/electron`
    expect(fs.readFileSync(`${electron}/dist/Electron`, "utf8")).toBe("binary")
    expect(fs.readFileSync(`${electron}/path.txt`, "utf8")).toBe("dist/Electron")
  })
})

describe("bareUpstream", () => {
  it("has a main branch to push to when the checkout is on another branch", () => {
    const main = repo()
    git(main, "checkout", "--quiet", "-b", "worktrees-ready")
    const upstream = bareUpstreamOf(main)
    made.push(upstream.root)
    const bare = upstream.url.replace("file://", "")
    expect(git(bare, "rev-parse", "--abbrev-ref", "HEAD")).toBe("main")
    upstream.ship("file.txt", (text) => `${text}more\n`, "shipped")
    expect(git(bare, "show", "main:file.txt")).toBe("one\nmore")
  })

  it("still works on main", () => {
    const main = repo()
    const upstream = bareUpstreamOf(main)
    made.push(upstream.root)
    upstream.ship("file.txt", () => "x\n", "shipped")
    expect(git(upstream.url.replace("file://", ""), "log", "-1", "--format=%s", "main")).toBe("shipped")
  })
})
