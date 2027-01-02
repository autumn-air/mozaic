import { spawnSync } from "node:child_process"
import {
  chmodSync,
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import path from "node:path"
import { afterEach, beforeEach, describe, expect, it } from "vitest"
import app from "../package.json"

const source = path.join(import.meta.dirname, "../../scripts/package")
const electron = "node_modules/electron/dist/Electron.app/Contents/MacOS/Electron"

let root: string

const program = (file: string, body = "") => {
  const full = path.join(root, file)
  mkdirSync(path.dirname(full), { recursive: true })
  writeFileSync(
    full,
    `#!/bin/sh\n{ printf '%s' "$(basename "$0")"; for each in "$@"; do printf '|%s' "$each"; done; echo; } >> "${root}/ran"\n${body}\n`,
  )
  chmodSync(full, 0o755)
}

beforeEach(() => {
  root = mkdtempSync(path.join(tmpdir(), "mz-package-"))
  for (const dir of ["app", "scripts", "extensions/git", "target"]) mkdirSync(path.join(root, dir), { recursive: true })
  for (const file of ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml"]) writeFileSync(path.join(root, file), "")
  copyFileSync(source, path.join(root, "scripts/package"))
  program("scripts/icon-set")
  program(electron)
  program("bin/bunx")
  program("bin/rsync")
  program("bin/node", `mkdir -p "$(dirname "${root}/${electron}")"; cp "${root}/bin/rsync" "${root}/${electron}"`)
  program("bin/plutil", 'echo "$APP_SAYS"')
  program("bin/bun", '[ "$1" != scripts/packageVersion.ts ] || echo "$MOZAIC_VERSION"')
  program(
    "bin/cargo",
    `mkdir -p target/release; for each in mozaicd mozaic mozaic-pty; do cp "${root}/bin/rsync" "target/release/$each"; done`,
  )
})

afterEach(() => {
  rmSync(root, { recursive: true, force: true })
})

const run = (args: readonly string[] = [], { says = "0.2.0" } = {}) => {
  const { status, stderr } = spawnSync(path.join(root, "scripts/package"), args, {
    encoding: "utf8",
    env: { PATH: `${root}/bin:/usr/bin:/bin`, MOZAIC_VERSION: "0.2.0+abc", APP_SAYS: says },
  })
  const ran = readFileSync(path.join(root, "ran"), "utf8").trim().split("\n")
  return { status, stderr, lines: ran, programs: ran.map((line) => line.split("|")[0]) }
}

const BUILD = ["cargo", "rsync", "mozaic", "bun", "Electron", "icon-set"]
const BUNDLE = ["bunx", "plutil"]

const order = (programs: readonly (string | undefined)[]) => {
  const [asked, ...rest] = programs
  expect(asked).toBe("bun")
  return rest.filter((name, index) => name !== rest[index - 1])
}

describe("packaging Mozaic in stages", () => {
  it("builds and then bundles when no stage is named", () => {
    const { status, programs } = run()
    expect(status).toBe(0)
    expect(order(programs)).toEqual([...BUILD, ...BUNDLE])
  })

  it("only builds in the build stage", () => expect(order(run(["build"]).programs)).toEqual(BUILD))

  it("compiles nothing in the bundle stage", () => expect(order(run(["bundle"]).programs)).toEqual(BUNDLE))

  it.each([[[]], [["bundle"]]])("gives electron-builder the arguments after the stage whole (%j)", (stage) => {
    const { lines } = run([...stage, "-c.mac.identity=-", "two words"])
    expect(lines.find((line) => line.startsWith("bunx"))).toBe(
      "bunx|electron-builder|--mac|dmg|--publish|never|-c.extraMetadata.version=0.2.0|-c.mac.identity=-|two words",
    )
  })

  it.each([[[]], [["bundle"]]])("fails when the built app says another version (%j)", (stage) => {
    const { status, stderr } = run(stage, { says: "0.1.0" })
    expect(status).toBe(1)
    expect(stderr).toContain("scripts/package: the app says 0.1.0, not 0.2.0")
  })

  it("builds the extensions with the release build, the only one it makes", () => {
    const { lines } = run(["build"])
    expect(lines.filter((line) => line.startsWith("cargo"))).toEqual(["cargo|build|--quiet|--release|-p|mozaicd"])
    expect(lines).toContain("mozaic|build|extensions/git/|--into|target/sdk/target/extensions/git|--release")
  })

  it("installs Electron only when it is missing", () => {
    expect(run().programs).not.toContain("node")
    rmSync(path.join(root, "node_modules"), { recursive: true })
    rmSync(path.join(root, "ran"))
    expect(run().lines).toContain("node|node_modules/electron/install.js")
    expect(existsSync(path.join(root, electron))).toBe(true)
  })
})

describe("what the app's signer skips", () => {
  const skipped = new RegExp(app.build.mac.signIgnore)
  const sdk = "/x/Mozaic.app/Contents/Resources/sdk"

  it.each(["target/extensions/git/reactor.wasm", "templates/app/picture.png"])("skips %s in the SDK", (file) =>
    expect(skipped.test(`${sdk}/${file}`)).toBe(true),
  )

  it.each([`${sdk}/target/release/mozaicd`, "/x/Mozaic.app/Contents/MacOS/Mozaic"])("signs %s", (file) =>
    expect(skipped.test(file)).toBe(false),
  )
})
