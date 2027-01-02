import { describe, expect, it } from "vitest"
import { compareVersions, newerDialog, parseVersion, versionStep } from "../src/main/version.ts"

const version = (numbers: readonly [number, number, number], prerelease: readonly string[] = [], build = "") => ({
  numbers,
  prerelease,
  build,
})

describe("reading a version", () => {
  it.each([
    ["0.2.0", version([0, 2, 0])],
    ["0.2.0-rc.1", version([0, 2, 0], ["rc", "1"])],
    ["0.2.0+abc", version([0, 2, 0], [], "abc")],
    ["0.2.0-rc.1+abc.01", version([0, 2, 0], ["rc", "1"], "abc.01")],
    ["10.20.30-alpha-1.x", version([10, 20, 30], ["alpha-1", "x"])],
  ])("reads %s", (text, parsed) => expect(parseVersion(text)).toEqual(parsed))

  it.each([
    "v0.2.0",
    "0.2",
    "01.2.0",
    "",
    "1.0.0-01",
    "1.0.0-",
    "1.0.0+",
    "1.0.0-rc..1",
    " 1.0.0",
    "1.0.0\n",
    `1.0.0-${"a".repeat(251)}`,
  ])("refuses %j", (text) => expect(parseVersion(text)).toBeNull())

  it("reads 256 characters and no more", () => {
    expect(parseVersion(`1.0.0-${"a".repeat(250)}`)).not.toBeNull()
  })
})

describe("comparing versions", () => {
  const order = (one: string, other: string) => {
    const [first, second] = [parseVersion(one), parseVersion(other)]
    if (!first || !second) throw new Error(`${one} or ${other} isn't a version`)
    return Math.sign(compareVersions(first, second))
  }

  const oldestFirst = [
    "0.1.9",
    "0.2.0-rc.2",
    "0.2.0-rc.10",
    "0.2.0",
    "0.2.1-rc.1",
    "0.10.0",
    "1.0.0-alpha",
    "1.0.0-alpha.1",
    "1.0.0-alpha.beta",
    "1.0.0-beta",
    "1.0.0-beta.2",
    "1.0.0-beta.11",
    "1.0.0-rc.1",
    "1.0.0",
    "1.0.1-20270101120000001",
    "1.0.1-20270101120000002",
    "1.0.1-120270101120000001",
    "1.0.1",
    "2.0.0",
    "2.1.0",
    "2.1.1",
  ]

  it("puts every version before each one that comes after it", () => {
    oldestFirst.forEach((one, at) => {
      oldestFirst.forEach((other, otherAt) => {
        expect([one, other, order(one, other)]).toEqual([one, other, Math.sign(at - otherAt)])
      })
    })
  })

  it("ignores build metadata", () => {
    expect(order("0.2.0+aaa", "0.2.0+bbb")).toBe(0)
    expect(order("0.2.0-rc.1+aaa", "0.2.0-rc.1")).toBe(0)
  })
})

describe("what the window does about the running daemon's version", () => {
  const own = "0.2.0+aaa"
  const said = (text: string) => ({ kind: "said", text }) as const
  const silent = { kind: "silent" } as const
  const unknown = { kind: "unknown" } as const
  const origins = ["app", "elsewhere"] as const

  it.each([null, "", "banana"])("looks only at the build when its own version is %j", (none) => {
    for (const from of origins)
      for (const running of [said("0.1.9"), said("0.2.0"), said("0.3.0"), said("banana"), silent, unknown])
        expect(versionStep({ own: none, running, from })).toEqual({ kind: "build" })
  })

  it.each([
    ["nothing it could hear", unknown, { kind: "build" }],
    ["garbage", said("banana"), { kind: "unreadable", text: "banana" }],
    ["an empty version", said(""), { kind: "unreadable", text: "" }],
    ["the same version", said("0.2.0+aaa"), { kind: "build" }],
    ["the same version of another build", said("0.2.0+bbb"), { kind: "build" }],
  ])("does the same wherever the daemon is from, for %s", (_, running, step) => {
    for (const from of origins) expect(versionStep({ own, running, from })).toEqual(step)
  })

  it.each([said("0.1.9+bbb"), said("0.2.0-rc.1+bbb"), silent])(
    "replaces an app's older daemon when quiet: %j",
    (running) => expect(versionStep({ own, running, from: "app" })).toEqual({ kind: "replace" }),
  )

  it.each([said("0.1.9+bbb"), said("0.2.0-rc.1+bbb"), silent])("asks about another's older daemon: %j", (running) =>
    expect(versionStep({ own, running, from: "elsewhere" })).toEqual({ kind: "ask" }),
  )

  it.each([
    ["0.2.1-rc.1+bbb", "0.2.1-rc.1"],
    ["0.3.0", "0.3.0"],
  ])("leaves the newer %s alone and says so", (text, running) => {
    for (const from of origins)
      expect(versionStep({ own, running: said(text), from })).toEqual({
        kind: "newer",
        newer: { own: "0.2.0", running, from },
      })
  })
})

describe("saying a newer Mozaic is running", () => {
  const versions = { own: "0.2.0", running: "0.3.0" }

  it("sends you to the newer app", () => {
    expect(newerDialog({ ...versions, from: "app" })).toEqual({
      message: "A newer Mozaic is already running",
      detail:
        "Mozaic 0.3.0 is running in the background, and this is Mozaic 0.2.0. Quit this one and open the newer app. If you open this one anyway, some things may not work.",
    })
  })

  it("says how to stop a checkout's", () => {
    expect(newerDialog({ ...versions, from: "elsewhere" })).toEqual({
      message: "A newer Mozaic is already running",
      detail:
        "Mozaic 0.3.0 is running in the background from a checkout, and this is Mozaic 0.2.0. Quit this one, or run mozaic stop in that checkout and open this one again. If you open this one anyway, some things may not work.",
    })
  })
})
