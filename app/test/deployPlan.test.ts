import { describe, expect, it } from "vitest"
import {
  type Asked,
  describeChanges,
  mergedFrom,
  readyToDeploy,
  splitByRestart,
  stepsFor,
  type Waiting,
  waitUntilQuiet,
} from "../../scripts/deployPlan.ts"

const nothing = { install: false, fetchAgent: false, rust: false, window: false }

describe("what a merge needs built", () => {
  it("builds everything when there is no earlier deploy to compare with", () => {
    expect(stepsFor(null)).toEqual({ install: true, fetchAgent: true, rust: true, window: true })
  })

  it("builds nothing for docs", () => {
    expect(stepsFor(["docs/release-1.md", "README.md", "docs/decisions/README.md"])).toEqual(nothing)
  })

  it("builds the window for a change under app", () => {
    expect(stepsFor(["app/src/renderer/hosts.ts"])).toEqual({ ...nothing, window: true })
  })

  it("builds the Rust side, and the window with it, for an extension or a daemon change", () => {
    const both = { ...nothing, rust: true, window: true }
    expect(stepsFor(["extensions/agent/src/lib.rs"])).toEqual(both)
    expect(stepsFor(["crates/mozaicd/src/core.rs"])).toEqual(both)
    expect(stepsFor(["wit/ui.wit"])).toEqual(both)
    expect(stepsFor(["Cargo.lock"])).toEqual(both)
  })

  it("installs packages only when a manifest or the lockfile changed", () => {
    expect(stepsFor(["bun.lock"]).install).toBe(true)
    expect(stepsFor(["app/package.json"]).install).toBe(true)
    expect(stepsFor(["app/src/main/main.ts"]).install).toBe(false)
  })

  it("fetches the agent's tools only when their script changed", () => {
    expect(stepsFor(["scripts/fetch-agent"]).fetchAgent).toBe(true)
    expect(stepsFor(["scripts/build-wasm"]).fetchAgent).toBe(false)
  })
})

describe("what waits for Claude to be quiet", () => {
  it("lands everything at once when agent did not change", () => {
    const split = splitByRestart({ extensions: ["git", "file"], window: true })
    expect(split.now).toEqual({ extensions: ["git", "file"], window: true })
    expect(split.held).toEqual({ extensions: [], window: false })
  })

  it("holds agent, and the window with it, and lands the other extensions at once", () => {
    const split = splitByRestart({ extensions: ["git", "agent"], window: true })
    expect(split.now).toEqual({ extensions: ["git"], window: false })
    expect(split.held).toEqual({ extensions: ["agent"], window: true })
  })

  it("holds agent alone when the window did not change", () => {
    expect(splitByRestart({ extensions: ["agent"], window: false }).held).toEqual({
      extensions: ["agent"],
      window: false,
    })
  })

  it("names what changed", () => {
    expect(describeChanges({ extensions: ["agent"], window: true })).toEqual(["extension agent", "the window"])
  })
})

describe("the merges a deploy lists", () => {
  it("takes the title and the D number from a commit's subject", () => {
    expect(mergedFrom("abc1234", "mozaic claudes (D334, Release 1, slice 8): Deploy on merge's second phase")).toEqual({
      commit: "abc1234",
      title: "mozaic claudes",
      decision: "D334",
    })
  })

  it("keeps a subject with no D number whole", () => {
    expect(mergedFrom("abc1234", "Fix a typo")).toEqual({ commit: "abc1234", title: "Fix a typo", decision: null })
  })
})

describe("when the watcher deploys", () => {
  const base = { head: "b", settled: "a", seen: "b", seenAt: 0, now: 30_000, debounce: 30_000 }

  it("waits until main has stood still for the debounce", () => {
    expect(readyToDeploy({ ...base, now: 29_999 })).toBe(false)
    expect(readyToDeploy(base)).toBe(true)
  })

  it("does nothing for a commit it already dealt with", () => {
    expect(readyToDeploy({ ...base, settled: "b" })).toBe(false)
  })

  it("waits when main moved since it last looked", () => {
    expect(readyToDeploy({ ...base, seen: "a" })).toBe(false)
  })
})

const waiting = (replies: readonly Asked[], extra: Partial<Waiting> = {}) => {
  const said: string[] = []
  const sleeps: number[] = []
  let asked = 0
  const parts: Waiting = {
    ask: async () => replies[Math.min(asked++, replies.length - 1)] as Asked,
    forced: () => false,
    superseded: () => false,
    sleep: async (ms) => {
      sleeps.push(ms)
    },
    say: (line) => said.push(line),
    ...extra,
  }
  return { parts, said, sleeps, asks: () => asked }
}

describe("waiting for Claude to be quiet", () => {
  it("lands at once when mozaic claudes says nothing is running", async () => {
    const run = waiting([{ exit: 0, output: "" }])
    expect(await waitUntilQuiet(run.parts)).toBe("quiet")
    expect(run.sleeps).toEqual([])
  })

  it("keeps asking while Claude is busy and says why once", async () => {
    const busy = { exit: 1, output: "mozaic · api: a command is running\n" }
    const run = waiting([busy, busy, { exit: 0, output: "" }])
    expect(await waitUntilQuiet(run.parts)).toBe("quiet")
    expect(run.asks()).toBe(3)
    expect(run.sleeps).toHaveLength(2)
    expect(run.said).toEqual(["waiting for Claude to be quiet:\nmozaic · api: a command is running"])
  })

  it("treats a terminal it could not read as busy", async () => {
    const run = waiting([
      { exit: 2, output: "mozaic · api: couldn't tell\n" },
      { exit: 0, output: "" },
    ])
    expect(await waitUntilQuiet(run.parts)).toBe("quiet")
    expect(run.asks()).toBe(2)
  })

  it("treats a command that could not run as busy", async () => {
    const run = waiting([
      { exit: null, output: "" },
      { exit: 0, output: "" },
    ])
    expect(await waitUntilQuiet(run.parts)).toBe("quiet")
    expect(run.said).toEqual(["waiting for Claude to be quiet:\nmozaic claudes exited null"])
  })

  it("stops waiting when Deploy now is asked for", async () => {
    const run = waiting([{ exit: 1, output: "busy" }], { forced: () => true })
    expect(await waitUntilQuiet(run.parts)).toBe("forced")
    expect(run.asks()).toBe(0)
  })

  it("tells the chip why each time the reason changes", async () => {
    const reasons: string[] = []
    const a = { exit: 1, output: "mozaic · api: running Bash\n" }
    const b = { exit: 1, output: "mozaic · web: 2 subagents working\n" }
    const run = waiting([a, a, b, { exit: 0, output: "" }], { reason: (why) => reasons.push(why) })
    expect(await waitUntilQuiet(run.parts)).toBe("quiet")
    expect(reasons).toEqual(["mozaic · api: running Bash", "mozaic · web: 2 subagents working"])
  })

  it("stops waiting when Deploy now is clicked, which is answered after a look", async () => {
    const run = waiting([{ exit: 1, output: "busy" }], { forced: async () => true })
    expect(await waitUntilQuiet(run.parts)).toBe("forced")
    expect(run.asks()).toBe(0)
  })

  it("stops waiting when main moves", async () => {
    let looks = 0
    const run = waiting([{ exit: 1, output: "busy" }], { superseded: () => ++looks > 1 })
    expect(await waitUntilQuiet(run.parts)).toBe("superseded")
    expect(run.asks()).toBe(1)
  })
})
