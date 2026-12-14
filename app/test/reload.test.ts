import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import os from "node:os"
import path from "node:path"
import { afterEach, describe, expect, it } from "vitest"
import { isQuiet, nextStep, QUIET_AFTER_MS, readFingerprint, watchBuilds, whatChanged } from "../src/main/reload.ts"

const folders: string[] = []

const pause = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms))

const built = (files: Record<string, string>) => {
  const dist = mkdtempSync(path.join(os.tmpdir(), "mozaic-dist-"))
  folders.push(dist)
  for (const [name, text] of Object.entries(files)) writeFileSync(path.join(dist, name), text)
  return dist
}

const FILES = { "main.cjs": "main", "preload.cjs": "preload", "renderer.js": "renderer", "index.html": "page" }

afterEach(() => {
  for (const folder of folders.splice(0)) rmSync(folder, { recursive: true, force: true })
})

describe("what a new build changes", () => {
  it("sees nothing when the same files are built again", () => {
    const loaded = readFingerprint(built(FILES))
    const again = readFingerprint(built(FILES))
    expect(loaded && again && whatChanged(loaded, again)).toBe("nothing")
  })

  it("fingerprints a build that has folders, such as third-party", () => {
    const folder = built(FILES)
    mkdirSync(path.join(folder, "third-party"))
    writeFileSync(path.join(folder, "third-party", "grammar.json"), "one")
    const loaded = readFingerprint(folder)
    expect(loaded).not.toBeNull()
    writeFileSync(path.join(folder, "third-party", "grammar.json"), "two")
    const now = readFingerprint(folder)
    expect(loaded && now && whatChanged(loaded, now)).toBe("reload")
  })

  it("reloads for the renderer, the styles, and the preload", () => {
    const loaded = readFingerprint(built(FILES))
    for (const changed of ["renderer.js", "preload.cjs", "index.html"]) {
      const now = readFingerprint(built({ ...FILES, [changed]: "different" }))
      expect(loaded && now && whatChanged(loaded, now)).toBe("reload")
    }
    const styled = readFingerprint(built({ ...FILES, "styles.css": "a {}" }))
    expect(loaded && styled && whatChanged(loaded, styled)).toBe("reload")
  })

  it("restarts for the main process, even when the renderer changed too", () => {
    const loaded = readFingerprint(built(FILES))
    const now = readFingerprint(built({ ...FILES, "main.cjs": "new main", "renderer.js": "new" }))
    expect(loaded && now && whatChanged(loaded, now)).toBe("restart")
  })

  it("has no fingerprint while a build is between swaps", () => {
    expect(readFingerprint(path.join(os.tmpdir(), "mozaic-no-such-dist"))).toBeNull()
    expect(readFingerprint(built({ "main.cjs": "main" }))).toBeNull()
  })
})

describe("the quiet moment", () => {
  const at = (idle: number, focused: boolean) => ({ now: 100_000, lastActive: 100_000 - idle, focused })

  it("waits for ten seconds without typing, clicking, or dragging", () => {
    expect(isQuiet(at(QUIET_AFTER_MS - 1, true))).toBe(false)
    expect(isQuiet(at(QUIET_AFTER_MS, true))).toBe(true)
  })

  it("is quiet at once while Mozaic isn't the front app", () => {
    expect(isQuiet(at(0, false))).toBe(true)
  })

  it("reloads once every window is quiet, waits while one isn't, and drops a build that no longer differs", () => {
    const loaded = readFingerprint(built(FILES))
    const next = readFingerprint(built({ ...FILES, "renderer.js": "new" }))
    if (!loaded || !next) throw new Error("no fingerprint")
    expect(nextStep(loaded, next, [at(0, true), at(QUIET_AFTER_MS, true)])).toBe("wait")
    expect(nextStep(loaded, next, [at(QUIET_AFTER_MS, true), at(0, false)])).toBe("reload")
    expect(nextStep(loaded, loaded, [at(0, false)])).toBe("drop")
    expect(nextStep(loaded, null, [at(0, false)])).toBe("drop")
  })

  it("restarts for a new main process once every window is quiet, and waits while one isn't", () => {
    const loaded = readFingerprint(built(FILES))
    const next = readFingerprint(built({ ...FILES, "main.cjs": "new main", "renderer.js": "new" }))
    if (!loaded || !next) throw new Error("no fingerprint")
    expect(nextStep(loaded, next, [at(0, true)])).toBe("wait")
    expect(nextStep(loaded, next, [at(QUIET_AFTER_MS, true), at(0, true)])).toBe("wait")
    expect(nextStep(loaded, next, [at(QUIET_AFTER_MS, true), at(0, false)])).toBe("restart")
    expect(nextStep(loaded, null, [at(0, false)])).toBe("drop")
  })
})

describe("watching for a build", () => {
  it("fires once after a dist swap, and ignores other files", async () => {
    const app = built({})
    let calls = 0
    const stop = watchBuilds(app, () => {
      calls += 1
    })
    await pause(500)
    writeFileSync(path.join(app, "package.json"), "{}")
    mkdirSync(path.join(app, "dist.next"))
    writeFileSync(path.join(app, "dist.next", "index.html"), "x")
    const waited = Date.now()
    while (calls === 0 && Date.now() - waited < 10_000) await pause(50)
    await pause(1_000)
    stop()
    expect(calls).toBe(1)
  }, 15_000)
})
