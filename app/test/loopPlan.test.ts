import { describe, expect, it } from "vitest"
import {
  changedWorkspace,
  compilerProblems,
  extensionChecks,
  hasReactorFeature,
  packageName,
  runsBuildOrTest,
  shortErrors,
  testSummary,
  worktreeRoot,
} from "../../scripts/loopPlan.ts"

describe("which commands build or test", () => {
  it("matches the scripts, cargo test and nextest, and mozaic build and test", () => {
    for (const command of [
      "scripts/build-wasm",
      "scripts/test-rust -E 'test(sections)'",
      "scripts/test-changed",
      "/tmp/mozaic-wt-x/scripts/build-wasm",
      "cargo test -p agent-extension",
      "cargo +1.99.1 nextest run --workspace",
      "mozaic build extensions/git --into target/extensions/git",
      "target/debug/mozaic test extensions/git",
      "cargo run -q -p mozaicd --bin mozaic -- build extensions/git",
    ]) {
      expect(runsBuildOrTest(command), command).toBe(true)
    }
  })

  it("sees through wrappers, assignments, and chains", () => {
    expect(runsBuildOrTest("cd /tmp/mozaic-wt-x && MOZAIC_BUILD_JOBS=3 scripts/build-wasm < /dev/null")).toBe(true)
    expect(runsBuildOrTest("export A=1; perl -e 'alarm 2400; exec @ARGV' scripts/build-wasm < /dev/null")).toBe(true)
    expect(runsBuildOrTest("nice -n 10 cargo test")).toBe(true)
    expect(runsBuildOrTest("nice cargo test")).toBe(true)
    expect(runsBuildOrTest("git status | cat && cargo nextest run")).toBe(true)
  })

  it("skips everything else, including text that only mentions a build", () => {
    for (const command of [
      "git commit -m 'scripts/build-wasm is faster'",
      "grep -rn 'cargo test' docs",
      "cargo check -p agent-extension",
      "cargo build -p mozaicd",
      "mozaic ext list",
      "cat scripts/build-wasm",
      "scripts/loop agent",
      "ls",
    ]) {
      expect(runsBuildOrTest(command), command).toBe(false)
    }
  })
})

describe("which worktree a command belongs to", () => {
  const exists = (known: string[]) => (path: string) => known.includes(path)

  it("takes the working folder first", () => {
    expect(
      worktreeRoot(
        "/tmp/mozaic-wt-a/app",
        "cd /tmp/mozaic-wt-b && scripts/build-wasm",
        exists(["/tmp/mozaic-wt-a", "/tmp/mozaic-wt-b"]),
      ),
    ).toBe("/tmp/mozaic-wt-a")
  })

  it("finds the one the command changes into", () => {
    expect(
      worktreeRoot("/Users/a/source/mozaic", "cd /tmp/mozaic-wt-x && scripts/build-wasm", exists(["/tmp/mozaic-wt-x"])),
    ).toBe("/tmp/mozaic-wt-x")
  })

  it("does not mistake a build folder for a worktree", () => {
    const command = "export CARGO_TARGET_DIR=/tmp/mozaic-wt-x-target; cd /tmp/mozaic-wt-x && cargo test"
    expect(worktreeRoot("/Users/a/source/mozaic", command, exists(["/tmp/mozaic-wt-x"]))).toBe("/tmp/mozaic-wt-x")
  })

  it("is nothing in the main checkout or when the folder is missing", () => {
    expect(worktreeRoot("/Users/a/source/mozaic", "scripts/build-wasm", exists([]))).toBeNull()
    expect(worktreeRoot("/Users/a/source/mozaic", "cd /tmp/mozaic-wt-gone && cargo test", exists([]))).toBeNull()
  })
})

describe("what changed", () => {
  it("names the extensions and shared crates with Rust changes", () => {
    expect(
      changedWorkspace([
        "extensions/agent/src/lib.rs",
        "extensions/agent/wit/agent.wit",
        "extensions/git/Cargo.toml",
        "fixtures/extensions/echo/src/lib.rs",
        "crates/mozaic-fold/src/lib.rs",
        "crates/mozaicd/build.rs",
      ]),
    ).toEqual({
      extensions: ["extensions/agent", "extensions/git", "fixtures/extensions/echo"],
      crates: ["crates/mozaic-fold", "crates/mozaicd"],
    })
  })

  it("ignores the window, docs, shared WIT, and scripts", () => {
    expect(
      changedWorkspace([
        "app/src/renderer/hosts.ts",
        "docs/release-1.md",
        "README.md",
        "wit/ui.wit",
        "scripts/loop",
        "extensions/agent/README.md",
      ]),
    ).toEqual({ extensions: [], crates: [] })
  })
})

describe("what the check runs", () => {
  it("checks folds and reactor for an extension with both", () => {
    const [folds, reactor] = extensionChecks("extensions/agent", true)
    expect(folds?.args).toEqual([
      "check",
      "--quiet",
      "--target",
      "wasm32-unknown-unknown",
      "--manifest-path",
      "extensions/agent/Cargo.toml",
      "--no-default-features",
      "--features",
      "folds",
    ])
    expect(reactor?.args).toContain("wasm32-wasip2")
    expect(reactor?.args.slice(-2)).toEqual(["--features", "reactor"])
  })

  it("checks only folds, with default features, when there is no reactor feature", () => {
    const checks = extensionChecks("extensions/web", false)
    expect(checks).toHaveLength(1)
    expect(checks[0]?.args).not.toContain("--features")
  })

  it("reads the package name and the reactor feature from a manifest", () => {
    const manifest = `[package]\nname = "agent-extension"\n\n[features]\ndefault = ["folds", "reactor"]\nfolds = []\nreactor = []\n\n[dependencies]\n`
    expect(packageName(manifest)).toBe("agent-extension")
    expect(hasReactorFeature(manifest)).toBe(true)
    expect(hasReactorFeature(`[package]\nname = "x"\n[features]\nfolds = []\n`)).toBe(false)
    expect(hasReactorFeature(`[package]\nname = "x"\n`)).toBe(false)
  })
})

describe("short output", () => {
  const error = (message: string, line: number) =>
    JSON.stringify({
      reason: "compiler-message",
      message: {
        level: "error",
        message,
        code: { code: "E0425" },
        spans: [{ is_primary: true, file_name: "extensions/agent/src/lib.rs", line_start: line, column_start: 5 }],
      },
    })
  const warning = JSON.stringify({
    reason: "compiler-message",
    message: { level: "warning", message: "unused", spans: [] },
  })

  it("prints one line per compiler error and drops warnings and artifacts", () => {
    const stdout = [
      warning,
      JSON.stringify({ reason: "compiler-artifact" }),
      error("cannot find value `x`", 12),
      "not json",
    ].join("\n")
    expect(compilerProblems(stdout)).toHaveLength(1)
    expect(shortErrors(stdout, "")).toBe("extensions/agent/src/lib.rs:12:5: error[E0425]: cannot find value `x`")
  })

  it("caps the list and says how many more", () => {
    const stdout = Array.from({ length: 20 }, (_, index) => error("bad", index + 1)).join("\n")
    const lines = shortErrors(stdout, "").split("\n")
    expect(lines).toHaveLength(16)
    expect(lines.at(-1)).toBe("and 5 more")
  })

  it("falls back to the end of stderr when cargo said nothing as JSON", () => {
    expect(shortErrors("", "error: could not read manifest\n")).toBe("error: could not read manifest")
  })

  it("keeps only the summary line of a test run", () => {
    expect(testSummary("Starting 4 tests\n     Summary [   3.1s] 4 tests run: 4 passed, 0 skipped\n")).toBe(
      "Summary [   3.1s] 4 tests run: 4 passed, 0 skipped",
    )
  })
})
