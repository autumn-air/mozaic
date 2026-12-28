import { describe, expect, it } from "vitest"
import {
  type Asked,
  type DeployWait,
  daemonNeedsRestart,
  deployWaitFrom,
  describeChanges,
  dueWithoutQuiet,
  HEAVY,
  holdEndedBecause,
  holdEndsAt,
  mergedFrom,
  needsBuilding,
  niced,
  noticeNewCommits,
  planYours,
  reactorRestarts,
  reactorSignature,
  readyToDeploy,
  splitByRestart,
  stepsFor,
  stillShipped,
  touchesSharedTypes,
  type Waiting,
  waitUntilQuiet,
  wantsReleaseDaemon,
  yoursLine,
} from "../../scripts/deployPlan.ts"

const nothing = { install: false, fetchAgent: false, rust: false, window: false }

describe("what a merge needs built", () => {
  it("builds everything when there is no earlier deploy to compare with", () => {
    expect(stepsFor(null)).toEqual({ install: true, fetchAgent: true, rust: true, window: true })
  })

  it("builds nothing for docs", () => {
    expect(stepsFor(["CHANGELOG.md", "README.md", "docs/why.md"])).toEqual(nothing)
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
    expect(stepsFor(["scripts/agent/package-lock.json"]).fetchAgent).toBe(true)
    expect(stepsFor(["scripts/agent/claude-2.1.308.sha512"]).fetchAgent).toBe(true)
    expect(stepsFor(["scripts/build-wasm"]).fetchAgent).toBe(false)
  })
})

describe("what waits for Claude to be quiet", () => {
  it("lands everything at once when neither agent nor the daemon changed", () => {
    const split = splitByRestart({ extensions: ["git", "file"], daemon: false, window: true }, [])
    expect(split.now).toEqual({ extensions: ["git", "file"], daemon: false, window: true })
    expect(split.held).toEqual({ extensions: [], daemon: false, window: false })
  })

  it("holds agent, and the window with it, and lands the other extensions at once", () => {
    const split = splitByRestart({ extensions: ["git", "agent"], daemon: false, window: true }, ["agent"])
    expect(split.now).toEqual({ extensions: ["git"], daemon: false, window: false })
    expect(split.held).toEqual({ extensions: ["agent"], daemon: false, window: true })
  })

  it("holds agent alone when the window did not change", () => {
    expect(splitByRestart({ extensions: ["agent"], daemon: false, window: false }, ["agent"]).held).toEqual({
      extensions: ["agent"],
      daemon: false,
      window: false,
    })
  })

  it("holds the daemon, and the window with it, and lands the extensions at once", () => {
    const split = splitByRestart({ extensions: ["git"], daemon: true, window: true }, [])
    expect(split.now).toEqual({ extensions: ["git"], daemon: false, window: false })
    expect(split.held).toEqual({ extensions: [], daemon: true, window: true })
  })

  it("holds the daemon alone when nothing else changed", () => {
    const split = splitByRestart({ extensions: [], daemon: true, window: false }, [])
    expect(split.now).toEqual({ extensions: [], daemon: false, window: false })
    expect(split.held).toEqual({ extensions: [], daemon: true, window: false })
  })

  it("holds agent and the daemon together", () => {
    expect(splitByRestart({ extensions: ["agent"], daemon: true, window: false }, ["agent"]).held).toEqual({
      extensions: ["agent"],
      daemon: true,
      window: false,
    })
  })

  it("lands agent at once when only its folds changed and its reactor runs as it was", () => {
    const split = splitByRestart({ extensions: ["agent"], daemon: false, window: true }, [])
    expect(split.now).toEqual({ extensions: ["agent"], daemon: false, window: true })
    expect(split.held).toEqual({ extensions: [], daemon: false, window: false })
  })

  it("holds an agent with unchanged reactor when the daemon restarts with it", () => {
    expect(splitByRestart({ extensions: ["agent"], daemon: true, window: false }, []).held).toEqual({
      extensions: ["agent"],
      daemon: true,
      window: false,
    })
  })

  it("lands another extension whose reactor changed at once", () => {
    const split = splitByRestart({ extensions: ["devtools"], daemon: false, window: false }, ["devtools"])
    expect(split.now.extensions).toEqual(["devtools"])
    expect(split.held.extensions).toEqual([])
  })

  it("names what changed", () => {
    expect(describeChanges({ extensions: ["agent"], daemon: true, window: true })).toEqual([
      "extension agent",
      "the daemon",
      "the window",
    ])
  })
})

describe("whether the running daemon is out of date", () => {
  const running = { recorded: null, built: "new", binaryAt: null, startedAt: null }

  it("restarts when the built daemon differs from the one it was started from", () => {
    expect(daemonNeedsRestart({ ...running, recorded: "old" })).toBe(true)
  })

  it("keeps the daemon when a rebuild came out the same, however new the file is", () => {
    expect(daemonNeedsRestart({ ...running, recorded: "new", binaryAt: 200, startedAt: 100 })).toBe(false)
  })

  it("compares the binary with the socket when it never recorded one", () => {
    expect(daemonNeedsRestart({ ...running, binaryAt: 200, startedAt: 100 })).toBe(true)
    expect(daemonNeedsRestart({ ...running, binaryAt: 100, startedAt: 200 })).toBe(false)
  })

  it("keeps a daemon it cannot date", () => {
    expect(daemonNeedsRestart({ ...running, binaryAt: 200 })).toBe(false)
    expect(daemonNeedsRestart({ ...running, startedAt: 100 })).toBe(false)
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

describe("how long a restart is held, from ~/.config/mozaic/deploy-wait", () => {
  const MINUTE = 60_000
  const busy = { exit: 1, output: "mozaic · api: a command is running\n" }

  const clocked = (waits: readonly string[], heldSince = 0) => {
    let clock = heldSince
    let looks = 0
    const ends: (number | null)[] = []
    const run = waiting([busy], {
      sleep: async () => {
        clock += MINUTE
        looks += 1
      },
      superseded: () => looks > 100,
      limit: {
        wait: () => deployWaitFrom(waits[Math.min(looks, waits.length - 1)] ?? null),
        heldSince,
        now: () => clock,
        endsAt: (at) => ends.push(at),
      },
    })
    return { ...run, ends, minutes: () => (clock - heldSince) / MINUTE }
  }

  it.each<[string | null, DeployWait]>([
    ["quiet\n", { kind: "quiet" }],
    ["now\n", { kind: "now" }],
    ["15\n", { kind: "minutes", minutes: 15 }],
    [null, { kind: "quiet" }],
    ["", { kind: "quiet" }],
    ["soon", { kind: "quiet" }],
    ["0", { kind: "quiet" }],
    ["-5", { kind: "quiet" }],
    ["1.5", { kind: "quiet" }],
    ["15m", { kind: "quiet" }],
  ])("reads %j", (text, expected) => {
    expect(deployWaitFrom(text)).toEqual(expected)
  })

  it("is due at once for now, at the cap for minutes, and never for quiet", () => {
    expect(dueWithoutQuiet({ kind: "now" }, 0, 0)).toBe("now")
    expect(dueWithoutQuiet({ kind: "minutes", minutes: 15 }, 0, 15 * MINUTE - 1)).toBeNull()
    expect(dueWithoutQuiet({ kind: "minutes", minutes: 15 }, 0, 15 * MINUTE)).toBe("timed-out")
    expect(dueWithoutQuiet({ kind: "quiet" }, 0, 1e12)).toBeNull()
    expect(holdEndsAt({ kind: "quiet" }, 5)).toBeNull()
    expect(holdEndsAt({ kind: "minutes", minutes: 2 }, 5)).toBe(2 * MINUTE + 5)
  })

  it("does not ask mozaic claudes for now", async () => {
    const run = clocked(["now"])
    expect(await waitUntilQuiet(run.parts)).toBe("now")
    expect(run.asks()).toBe(0)
  })

  it("deploys when the minutes run out, even with unreadable terminals", async () => {
    const run = clocked(["3"])
    const unreadable = { ...run.parts, ask: async () => ({ exit: 2, output: "couldn't tell" }) }
    expect(await waitUntilQuiet(unreadable)).toBe("timed-out")
    expect(run.minutes()).toBe(3)
    expect(run.ends).toEqual([3 * MINUTE])
  })

  it("counts from the first hold, however often main moved since", async () => {
    const first = clocked(["15"], 0)
    const moved = { ...first.parts, superseded: () => first.minutes() >= 10 }
    expect(await waitUntilQuiet(moved)).toBe("superseded")
    const limit = first.parts.limit
    const again = waiting([busy], { limit: limit && { ...limit, now: () => 15 * MINUTE } })
    expect(await waitUntilQuiet(again.parts)).toBe("timed-out")
    expect(again.asks()).toBe(0)
  })

  it("applies a change made while holding", async () => {
    const run = clocked(["quiet", "quiet", "60", "2"])
    expect(await waitUntilQuiet(run.parts)).toBe("timed-out")
    expect(run.minutes()).toBe(3)
    expect(run.ends).toEqual([60 * MINUTE])
  })

  it("says why the hold ended", () => {
    const wait: DeployWait = { kind: "minutes", minutes: 15 }
    expect(holdEndedBecause("timed-out", wait)).toBe("the 15 minutes ran out, so deploying while Claude is busy")
    expect(holdEndedBecause("quiet", wait)).toBe("Claude is quiet")
    expect(holdEndedBecause("forced", wait)).toBe("Deploy now was asked for")
    expect(holdEndedBecause("now", { kind: "now" })).toBe("deploy-wait is now, so deploying without waiting for Claude")
  })
})

describe("whether a reactor restarts when its extension is installed", () => {
  const wit = `package mozaic:agent@0.13.0;

interface facts {
  record ready { name: string }
}

/// What it does.
interface requests {
  /// Ask.
  ask: func(question: string) -> result<_, string>
}

interface queries {
  running: func() -> bool
}

interface reacts {
  use facts.{ready};
}
`
  const installed = { wasm: "aaa", wit }

  it("keeps it running when the reactor, version, and its requests, reacts, and logs are the same", () => {
    expect(reactorRestarts({ wasm: "aaa", wit }, installed)).toBe(false)
  })

  it("keeps it running when only a query, a fact, or a comment changed", () => {
    const edited = wit
      .replace("running: func() -> bool", "running: func() -> bool\n  waiting: func() -> bool")
      .replace("record ready { name: string }", "record ready { name: string, at: option<u64> }")
      .replace("/// Ask.", "/// Ask it.")
    expect(reactorRestarts({ wasm: "aaa", wit: edited }, installed)).toBe(false)
  })

  it("restarts when the reactor's bytes changed", () => {
    expect(reactorRestarts({ wasm: "bbb", wit }, installed)).toBe(true)
  })

  it("restarts when a request was added or changed", () => {
    const added = wit.replace("ask: func", "cancel: func()\n  ask: func")
    expect(reactorRestarts({ wasm: "aaa", wit: added }, installed)).toBe(true)
  })

  it("restarts when what it reacts to changed", () => {
    expect(
      reactorRestarts({ wasm: "aaa", wit: wit.replace("use facts.{ready};", "use facts.{ready, gone};") }, installed),
    ).toBe(true)
  })

  it("restarts when a log was added", () => {
    expect(
      reactorRestarts({ wasm: "aaa", wit: `${wit}\ninterface logs {\n  use facts.{ready};\n}\n` }, installed),
    ).toBe(true)
  })

  it("restarts when the version changed", () => {
    expect(reactorRestarts({ wasm: "aaa", wit: wit.replace("@0.13.0", "@0.14.0") }, installed)).toBe(true)
  })

  it("restarts when nothing of it is installed yet, and not for an extension with no reactor", () => {
    expect(reactorRestarts({ wasm: "aaa", wit }, null)).toBe(true)
    expect(reactorRestarts({ wasm: null, wit }, { wasm: null, wit })).toBe(false)
    expect(reactorRestarts({ wasm: "aaa", wit }, { wasm: null, wit })).toBe(true)
  })

  it("reads the same signature however the interfaces are spaced", () => {
    expect(reactorSignature(wit)).toBe(reactorSignature(wit.replace(/\n {2}/g, "\n      ")))
  })
})

describe("which staged extensions still ship", () => {
  it("leaves out one whose source folder is gone, so a removed extension isn't installed again", () => {
    const sources = new Set(["agent", "ask-and-run"])
    expect(stillShipped(["agent", "scratch", "ask-and-run"], (name) => sources.has(name))).toEqual([
      "agent",
      "ask-and-run",
    ])
  })
})

describe("how a deploy step runs", () => {
  it("takes a build slot through scripts/heavy, then runs at a lower priority, so builds wait their turn on the efficiency cores", () => {
    expect(niced("cargo", ["build", "-p", "mozaicd"])).toEqual([
      HEAVY,
      ["nice", "-n", "10", "cargo", "build", "-p", "mozaicd"],
    ])
  })
})

describe("when a merge means rebuilding your own extensions", () => {
  it("rebuilds when the shared interfaces change", () => {
    expect(touchesSharedTypes(["wit/ui.wit"])).toBe(true)
    expect(touchesSharedTypes(["wit/reactor.wit"])).toBe(true)
    expect(touchesSharedTypes(["extensions/terminal/wit/terminal.wit"])).toBe(true)
    expect(touchesSharedTypes(["extensions/terminal/wit/history/terminal-1.wit"])).toBe(true)
    expect(touchesSharedTypes(["fixtures/extensions/echo/wit/echo.wit"])).toBe(true)
  })

  it("rebuilds when the crates an extension compiles with change", () => {
    expect(touchesSharedTypes(["crates/mozaic-ui/src/lib.rs"])).toBe(true)
    expect(touchesSharedTypes(["crates/mozaic-reactor/src/lib.rs"])).toBe(true)
    expect(touchesSharedTypes(["crates/mozaic-fold/src/lib.rs"])).toBe(true)
    expect(touchesSharedTypes(["crates/mozaic-wit-json/src/lib.rs"])).toBe(true)
    expect(touchesSharedTypes(["crates/mozaic-witgen/src/lib.rs"])).toBe(true)
    expect(touchesSharedTypes(["crates/mozaic-terminal/Cargo.toml"])).toBe(true)
  })

  it("rebuilds when the shared dependencies or the toolchain change", () => {
    expect(touchesSharedTypes(["Cargo.toml"])).toBe(true)
    expect(touchesSharedTypes(["rust-toolchain.toml"])).toBe(true)
    expect(touchesSharedTypes([".cargo/config.toml"])).toBe(true)
  })

  it("does not rebuild for what an extension is not built against", () => {
    expect(touchesSharedTypes(["crates/mozaicd/src/core.rs"])).toBe(false)
    expect(touchesSharedTypes(["crates/mozaic-host/src/lib.rs"])).toBe(false)
    expect(touchesSharedTypes(["crates/mozaic-test/src/lib.rs"])).toBe(false)
    expect(touchesSharedTypes(["extensions/agent/src/lib.rs"])).toBe(false)
    expect(touchesSharedTypes(["extensions/agent/mozaic.toml"])).toBe(false)
    expect(touchesSharedTypes(["app/src/renderer/hosts.ts"])).toBe(false)
    expect(touchesSharedTypes(["docs/reference.md", "scripts/deploy.ts", "Cargo.lock"])).toBe(false)
  })

  it("rebuilds when there is no earlier deploy to compare with", () => {
    expect(touchesSharedTypes(null)).toBe(true)
  })

  it("rebuilds when any one of many paths is shared", () => {
    expect(touchesSharedTypes(["docs/why.md", "extensions/git/src/lib.rs", "wit/ui.wit"])).toBe(true)
  })
})

describe("how the watcher tells you about your own extensions", () => {
  const queue = { name: "queue", folder: "/x/queue/extension", why: "shared types changed" as const }

  it("says a shared-types rebuild was rebuilt, with the reason", () => {
    expect(yoursLine(queue, true)).toBe("rebuilt your extension queue (shared types changed)")
  })

  it("says a failed build carried on", () => {
    expect(yoursLine(queue, false)).toBe(
      "couldn't rebuild your extension queue (shared types changed); the main deploy carries on, and devtools shows why",
    )
  })
})

describe("noticing new commits in your own extensions", () => {
  const queue = { name: "queue", folder: "/x/queue/extension" }
  const azure = { name: "azure-devops", folder: "/x/azure/extension" }
  const folders = [queue, azure]
  const never = () => false

  it("only remembers an extension it has not seen, because devtools built it when it was linked", () => {
    const planned = noticeNewCommits(
      { folders, known: {}, heads: { [queue.folder]: "a1", [azure.folder]: "b1" } },
      never,
    )
    expect(planned.builds).toEqual([])
    expect(planned.known).toEqual({ [queue.folder]: "a1", [azure.folder]: "b1" })
  })

  it("builds one whose head moved, and only that one", () => {
    const planned = noticeNewCommits(
      {
        folders,
        known: { [queue.folder]: "a1", [azure.folder]: "b1" },
        heads: { [queue.folder]: "a2", [azure.folder]: "b1" },
      },
      never,
    )
    expect(planned.builds).toEqual([{ ...queue, why: "new commits" }])
    expect(planned.known).toEqual({ [queue.folder]: "a2", [azure.folder]: "b1" })
  })

  it("builds nothing when no head moved", () => {
    const known = { [queue.folder]: "a1", [azure.folder]: "b1" }
    expect(noticeNewCommits({ folders, known, heads: known }, never).builds).toEqual([])
  })

  it("leaves one alone that is already built after its newest file, such as a save devtools built", () => {
    const planned = noticeNewCommits(
      { folders: [queue], known: { [queue.folder]: "a1" }, heads: { [queue.folder]: "a2" } },
      () => true,
    )
    expect(planned.builds).toEqual([])
    expect(planned.known).toEqual({ [queue.folder]: "a2" })
  })

  it("keeps what it knew about a folder it cannot read, and forgets one that is no longer listed", () => {
    const planned = noticeNewCommits(
      {
        folders,
        known: { [queue.folder]: "a1", "/x/gone": "z" },
        heads: { [queue.folder]: null, [azure.folder]: null },
      },
      never,
    )
    expect(planned.builds).toEqual([])
    expect(planned.known).toEqual({ [queue.folder]: "a1" })
  })

  it("does not build the same extension again after a failed build, because the head is remembered", () => {
    const first = noticeNewCommits(
      { folders: [queue], known: { [queue.folder]: "a1" }, heads: { [queue.folder]: "a2" } },
      never,
    )
    const second = noticeNewCommits({ folders: [queue], known: first.known, heads: { [queue.folder]: "a2" } }, never)
    expect(second.builds).toEqual([])
  })
})

describe("planning your own extensions' builds", () => {
  const queue = { name: "queue", folder: "/x/queue/extension" }
  const azure = { name: "azure-devops", folder: "/x/azure/extension" }
  const folders = [queue, azure]
  const heads = { [queue.folder]: "a2", [azure.folder]: "b1" }
  const known = { [queue.folder]: "a1", [azure.folder]: "b1" }

  it("rebuilds every one for shared types, and gives that as the one reason when a head moved too", () => {
    const planned = planYours({ folders, sharedTypes: true, known, heads }, () => false)
    expect(planned.builds).toEqual([
      { ...queue, why: "shared types changed" },
      { ...azure, why: "shared types changed" },
    ])
    expect(planned.known).toEqual(heads)
  })

  it("builds only what has new commits when shared types did not change", () => {
    const planned = planYours({ folders, sharedTypes: false, known, heads }, () => false)
    expect(planned.builds).toEqual([{ ...queue, why: "new commits" }])
  })

  it("builds nothing when there are no extensions of yours", () => {
    expect(planYours({ folders: [], sharedTypes: true, known: {}, heads: {} }, () => false)).toEqual({
      builds: [],
      known: {},
    })
  })
})

describe("whether an extension still needs building after its files changed", () => {
  it("needs it when its output is older than its newest file", () => {
    expect(needsBuilding(100, 200)).toBe(true)
  })

  it("does not when its output is as new as its newest file or newer", () => {
    expect(needsBuilding(200, 200)).toBe(false)
    expect(needsBuilding(300, 200)).toBe(false)
  })

  it("needs it when nothing is built yet, and not when there are no files to compare", () => {
    expect(needsBuilding(null, 200)).toBe(true)
    expect(needsBuilding(100, null)).toBe(false)
  })
})

describe("how the watcher tells you about your own extensions' new commits", () => {
  const queue = { name: "azure-devops", folder: "/x/azure", why: "new commits" as const }

  it("says it built it, with the reason", () => {
    expect(yoursLine(queue, true)).toBe("built your extension azure-devops (new commits)")
  })

  it("says a failed build carried on", () => {
    expect(yoursLine(queue, false)).toBe(
      "couldn't build your extension azure-devops (new commits); the main deploy carries on, and devtools shows why",
    )
  })
})

describe("building the faster daemon", () => {
  const rust = stepsFor(["crates/mozaicd/src/main.rs"])
  const window = stepsFor(["app/src/main/main.ts"])

  it("builds release only when the setting asks for it and Rust changed", () => {
    expect(wantsReleaseDaemon("debug", rust)).toBe(false)
    expect(wantsReleaseDaemon("release", rust)).toBe(true)
    expect(wantsReleaseDaemon("debug-then-release", rust)).toBe(true)
    expect(wantsReleaseDaemon("release", window)).toBe(false)
    expect(wantsReleaseDaemon("debug-then-release", stepsFor(null))).toBe(true)
  })
})
