import { describe, expect, it } from "vitest"
import {
  addedEntries,
  batchName,
  branchesIn,
  combineReady,
  failedTests,
  judgeStep,
  landedStep,
  markBranch,
  mergeFeatures,
  parseReady,
  pushCheckoutFault,
  scopeAfterMove,
  shouldStartBatch,
  signatureOf,
  statusOf,
  stepsFor,
  stillToPick,
  toldBy,
  waitingBranches,
  withBranch,
  withoutBranches,
} from "../../scripts/landPlan.ts"

const entry = (key: string) => `  {\n    key: "${key}",\n    title: "T ${key}",\n    how: "has {braces} in it",\n  },`
const file = (...keys: string[]) =>
  `import x\n\nexport const FEATURES: readonly Feature[] = [\n${keys.map(entry).join("\n")}\n]\n`

describe("the ready list", () => {
  it("keeps the order branches were added in, and each once", () => {
    expect(combineReady(["b", "a"], ["a", " c ", ""])).toEqual(["b", "a", "c"])
    expect(withBranch(["a"], "b")).toEqual(["a", "b"])
    expect(withBranch(["a", "b"], "a")).toEqual(["a", "b"])
  })

  it("drops the branches that landed", () => {
    expect(withoutBranches(["a", "b", "c"], ["b"])).toEqual(["a", "c"])
  })

  it("reads a damaged or missing file as empty", () => {
    expect(parseReady(null)).toEqual([])
    expect(parseReady("{")).toEqual([])
    expect(parseReady('{"a":1}')).toEqual([])
    expect(parseReady('["a", 3, "b"]')).toEqual(["a", "b"])
  })
})

describe("merging What's new entries", () => {
  it("puts the commit's added entries above head's, leaving head's own", () => {
    const head = file("head-new", "old")
    const merged = mergeFeatures(head, file("old"), file("mine", "old"))
    expect(merged).toBe(file("mine", "head-new", "old"))
  })

  it("adds nothing the commit did not add or head already has", () => {
    expect(addedEntries(file("a"), file("b", "a"), file("b", "a")).length).toBe(0)
    expect(mergeFeatures(file("a"), file("a"), file("a"))).toBe(file("a"))
  })

  it("is not fooled by braces inside an entry's words", () => {
    expect(addedEntries(file("a"), file("b", "a"), file("a"))).toEqual([entry("b")])
  })
})

describe("which checks run after main moved", () => {
  it("reruns only the window checks when the new commits touch the window, docs, features, or the changelog", () => {
    expect(scopeAfterMove(["app/src/renderer/x.ts", "docs/reference.md", "CHANGELOG.md"])).toBe("window")
    expect(scopeAfterMove([])).toBe("window")
  })

  it("reruns the whole tier when anything else moved", () => {
    expect(scopeAfterMove(["app/a.ts", "extensions/git/src/lib.rs"])).toBe("restart")
    expect(scopeAfterMove(["scripts/deploy.ts"])).toBe("restart")
  })

  it("runs the daemon's panel tests with the rest of its restart tests", () => {
    const daemon = stepsFor("restart").find((step) => step.label === "daemon tests")
    expect(daemon?.command).toEqual(expect.arrayContaining(["files::", "agent::", "panels::"]))
  })

  it("checks sketch's fuel in a release build, where no quick-build failure is excused", () => {
    const fuel = stepsFor("restart").find((step) => step.label === "sketch fuel in release")
    expect(fuel).toEqual({
      label: "sketch fuel in release",
      command: ["scripts/check-sketch-fuel"],
      heavy: true,
      release: true,
    })
    expect(stepsFor("window")).not.toContainEqual(fuel)
  })

  it("says how a batch ended, and that the push failed when it did", () => {
    expect(landedStep(false, false)).toBe("landed")
    expect(landedStep(true, true)).toBe("pushed")
    expect(landedStep(true, false)).toBe("landed, but the push failed")
  })

  it("has the window checks alone, and the tier ending with them", () => {
    const window = stepsFor("window").map((step) => step.label)
    expect(window).toEqual(["typecheck", "biome", "vitest"])
    const tier = stepsFor("restart")
    expect(tier.map((step) => step.label).slice(-3)).toEqual(window)
    expect(tier[0]?.command).toEqual(["scripts/build-wasm"])
    expect(tier.filter((step) => !step.heavy).map((step) => step.label)).toEqual(window)
  })
})

describe("judging a step", () => {
  const known = "slow_only_when_built_quick"
  const cargo = (names: string[]) => names.map((name) => `test ${name} ... FAILED`).join("\n")

  it("passes on exit 0", () => {
    expect(judgeStep(0, "", false)).toEqual({ kind: "pass", ignored: [] })
  })

  it("names the failing tests", () => {
    expect(failedTests(`${cargo(["a::b", "c::d"])}\nok\n FAIL  app/test/x.test.ts > it works`)).toEqual([
      "a::b",
      "c::d",
      "app/test/x.test.ts > it works",
    ])
  })

  it("names the failing tests in cargo's quiet output too", () => {
    const quiet = [
      "running 53 tests",
      "......................i.................. 41/53",
      "the_largest_sketch_draws_within_a_third_of_sketchs_budget --- FAILED",
      "...........",
      "failures:",
      "---- the_largest_sketch_draws_within_a_third_of_sketchs_budget stdout ----",
      "test result: FAILED. 51 passed; 1 failed; 1 ignored; 0 measured; 0 filtered out; finished in 19.28s",
    ].join("\n")
    expect(failedTests(quiet)).toEqual(["the_largest_sketch_draws_within_a_third_of_sketchs_budget"])
    expect(judgeStep(101, quiet, true).kind).toBe("fail")
    expect(failedTests("tests::other_one --- FAILED")).toEqual(["tests::other_one"])
  })

  it("shows only the first ten", () => {
    expect(failedTests(cargo(Array.from({ length: 14 }, (_, at) => `t${at}`))).length).toBe(10)
  })

  it("ignores the known failure in a quick build and says so", () => {
    const output = cargo([`tests::${known}`])
    expect(judgeStep(101, output, true, [known])).toEqual({ kind: "pass", ignored: [`tests::${known}`] })
  })

  it("does not ignore it in a release build, or with another failure beside it", () => {
    expect(judgeStep(101, cargo([`tests::${known}`]), false, [known]).kind).toBe("fail")
    expect(judgeStep(101, cargo([`tests::${known}`, "other::one"]), true, [known])).toEqual({
      kind: "fail",
      tests: [`tests::${known}`, "other::one"],
    })
  })

  it("fails with no names when the step broke without a failing test", () => {
    expect(judgeStep(1, "error: could not compile", true)).toEqual({ kind: "fail", tests: [] })
  })
})

describe("the commits a branch still brings", () => {
  it("leaves out those a branch it was built on already brought", () => {
    expect(stillToPick(["a", "b", "c"], new Set(["a", "b"]))).toEqual(["c"])
    expect(stillToPick(["a"], new Set())).toEqual(["a"])
  })
})

describe("the status", () => {
  it("lists each branch with its state and why", () => {
    let branches = waitingBranches(["a", "b", "c"])
    branches = markBranch(branches, "a", "in")
    branches = markBranch(branches, "b", "out", "needs a rebase onto main")
    expect(branchesIn(branches)).toEqual(["a"])
    expect(statusOf("1218-0900", "picking", branches)).toEqual({
      batch: "1218-0900",
      step: "picking",
      branches: [
        { branch: "a", state: "in", why: null },
        { branch: "b", state: "out", why: "needs a rebase onto main" },
        { branch: "c", state: "waiting", why: null },
      ],
    })
  })

  it("carries the failing step and tests, and what it ignored", () => {
    const status = statusOf("b", "failed", [], {
      failed: { step: "vitest", tests: ["x"] },
      ignored: ["y"],
    })
    expect(status.failed).toEqual({ step: "vitest", tests: ["x"] })
    expect(status.ignored).toEqual(["y"])
    expect("failed" in statusOf("b", "done", [])).toBe(false)
    expect("ignored" in statusOf("b", "done", [], { ignored: [] })).toBe(false)
  })

  it("carries why the push failed, in git's words, apart from a failed batch", () => {
    const pushFailed = { step: "git push", said: ["error: failed to push some refs"] }
    const status = statusOf("b", "landed, but the push failed", [], { pushFailed })
    expect(status.pushFailed).toEqual(pushFailed)
    expect("failed" in status).toBe(false)
    expect("pushFailed" in statusOf("b", "pushed", [])).toBe(false)
  })

  it("names a batch for the day and the minute", () => {
    expect(batchName(new Date(2026, 11, 18, 9, 5))).toBe("1218-0905")
  })
})

describe("reusing the push worktree", () => {
  const checkout = "/private/tmp/mozaic-wt-land-push"
  const intact = { folder: checkout, toplevel: checkout, changes: "", missing: [] }

  it("reuses one git agrees is a checkout with its files in place", () => {
    expect(pushCheckoutFault(intact)).toBe(null)
  })

  it("makes it again when the folder is gone", () => {
    expect(pushCheckoutFault({ ...intact, folder: null, toplevel: null, changes: null })).toBe("it isn't there")
  })

  it("makes it again when git sees no checkout there, or only one around it", () => {
    const fault = "git doesn't see a checkout there"
    expect(pushCheckoutFault({ ...intact, toplevel: null, changes: null })).toBe(fault)
    expect(pushCheckoutFault({ ...intact, toplevel: "/private/tmp" })).toBe(fault)
    expect(pushCheckoutFault({ ...intact, changes: null })).toBe(fault)
  })

  it("makes it again when tracked files are gone or changed", () => {
    expect(pushCheckoutFault({ ...intact, changes: "D package.json\n D scripts/land" })).toBe(
      "tracked files are missing or changed (2)",
    )
  })

  it("makes it again when what the push's checks need is gone", () => {
    expect(pushCheckoutFault({ ...intact, missing: ["node_modules/.bin", "target/extensions"] })).toBe(
      "missing: node_modules/.bin, target/extensions",
    )
  })
})

describe("what a failed command said", () => {
  it("keeps its last lines, without blank ones", () => {
    const output = `${Array.from({ length: 30 }, (_, at) => `line ${at}`).join("\n")}\n\nfatal: no\n\n`
    const said = toldBy(output)
    expect(said).toHaveLength(12)
    expect(said.at(-1)).toBe("fatal: no")
    expect(said[0]).toBe("line 19")
  })
})

describe("when the watcher starts a batch", () => {
  const base = {
    switchText: "on\n",
    ready: ["a"],
    locked: false,
    signature: signatureOf([{ branch: "a", sha: "1" }], "m1"),
    failedSignature: null,
  }

  it("starts when it is on, something is ready, and no batch holds the lock", () => {
    expect(shouldStartBatch(base)).toBe(true)
  })

  it("never starts when the switch is missing or not on", () => {
    expect(shouldStartBatch({ ...base, switchText: null })).toBe(false)
    expect(shouldStartBatch({ ...base, switchText: "off" })).toBe(false)
  })

  it("waits when nothing is ready or a batch is running", () => {
    expect(shouldStartBatch({ ...base, ready: [] })).toBe(false)
    expect(shouldStartBatch({ ...base, locked: true })).toBe(false)
  })

  it("does not start again over the same branches on the same main after a failure", () => {
    expect(shouldStartBatch({ ...base, failedSignature: base.signature })).toBe(false)
    const moved = signatureOf([{ branch: "a", sha: "1" }], "m2")
    expect(shouldStartBatch({ ...base, signature: moved, failedSignature: base.signature })).toBe(true)
    const pushed = signatureOf([{ branch: "a", sha: "2" }], "m1")
    expect(shouldStartBatch({ ...base, signature: pushed, failedSignature: base.signature })).toBe(true)
  })
})
