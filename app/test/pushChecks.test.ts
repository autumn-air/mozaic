import { spawnSync } from "node:child_process"
import { chmodSync, copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import path from "node:path"
import { afterEach, beforeEach, describe, expect, it } from "vitest"

const source = path.join(import.meta.dirname, "../../scripts/push-checks")

let home: string

beforeEach(() => {
  home = mkdtempSync(path.join(tmpdir(), "mz-push-checks-"))
  mkdirSync(path.join(home, "scripts"))
  mkdirSync(path.join(home, ".config/mozaic"), { recursive: true })
  copyFileSync(source, path.join(home, "scripts/push-checks"))
  writeFileSync(path.join(home, "scripts/budget"), '#!/bin/sh\necho "$@" > ran\nexit 7\n')
  chmodSync(path.join(home, "scripts/budget"), 0o755)
})

afterEach(() => {
  rmSync(home, { recursive: true, force: true })
})

const push = ({ file, env }: { file?: string; env?: string } = {}) => {
  if (file !== undefined) writeFileSync(path.join(home, ".config/mozaic/push-checks"), file)
  const { MOZAIC_PUSH_CHECKS: _choice, ...rest } = process.env
  const { status } = spawnSync(path.join(home, "scripts/push-checks"), {
    env: { ...rest, HOME: home, ...(env === undefined ? {} : { MOZAIC_PUSH_CHECKS: env }) },
  })
  return { status, tier: readFileSync(path.join(home, "ran"), "utf8").trim().split(" ").at(-1) }
}

describe("what a push checks", () => {
  it("runs the full tier when nothing is chosen", () => expect(push().tier).toBe("real"))
  it("runs the full tier for a choice it doesn't know", () => expect(push({ file: "none\n" }).tier).toBe("real"))
  it("leaves the suite to CI when the file says so", () => expect(push({ file: "ci\n" }).tier).toBe("light"))
  it("leaves the suite to CI when the environment says so", () => expect(push({ env: "ci" }).tier).toBe("light"))
  it("prefers the environment over the file", () => expect(push({ file: "ci\n", env: "full" }).tier).toBe("real"))
  it("fails when the tier it ran fails", () => {
    expect(push().status).toBe(7)
    expect(push({ env: "ci" }).status).toBe(7)
  })
})
