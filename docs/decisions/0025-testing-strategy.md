# 0025 Testing strategy

Status: accepted · Covers: D69–D72, D93, D101–D103, D169, D178, D252

## Context
ccx kept tests free of subprocesses by passing seams as parameters, and still found that "most of the bugs in this repo's history were assumptions that typechecked." Mozaic needs both: fast isolated tests and checks against the real system.

Three properties of the architecture make it cheap:
- Every capability is a WIT import, so a reactor's whole world can be faked.
- Folds are pure.
- WIT → Effect Schema gives TS a generator for every event type through Effect's `Arbitrary`, and the generator writes a proptest strategy for every Rust type.

## Decision
- **D69:** **Properties first for folds.** Every fold gets these properties from the generated arbitraries:
  - snapshot + tail = full replay
  - upcasting old versions gives the same state
  - every event sequence folds and every query answers, with no refusal or trap (settled in the slice 0 cleanup: a refused event stops its stream, so a fold that refuses input it could see is a bug)

  Example tests are for specific bugs, named after the bug. Tools: Effect's `Arbitrary` and `checkEffect` under vitest on the TS side, and proptest on the Rust side.
  - **Settled in M3 slice 0: the generator writes the Rust strategies.** Each package's `{stem}_strategies.rs` has a proptest strategy per WIT type, plus `any_fact`, `any_folded`, `any_query`, and `any_old_fact` across its history versions. `mozaic-fold-test` runs the three properties on any built fold. "Upcasting old versions gives the same state" is checked as: every old event upcasts the same way twice, the result passes the current version's validator, and it folds.
- **D70:** **`mozaic test` ships in the MVP.** It runs the real component against generated fake imports and scripted events, and asserts the emitted events and requests. The built-ins (git, agent) use the same harness.
- **D101 (slice 2):** **`mozaic test` starts as a Rust test API, and scenario files run on it once a non-Rust extension needs them.** A test loads an extension's built `reactor.wasm`, sends it requests and facts, plays scripted processes behind `spawn`, and checks what it logs, sends live, and replies, with the generated Rust types. Until scenario files exist, `mozaic test` runs an extension's own `cargo test` against its built component.
  - **Settled when built:** the harness is the `mozaic-test` crate. Its `Rig` opens the daemon's own `Core` (log, content store, fold host, reactor host, extension loading, and payload checks) on a temporary folder, with a `Processes` seam in the reactor host so `spawn` starts scripted processes instead of real ones. A test sends requests and facts with the generated types, reads what was logged, sent live, and folded, and answers each spawned process by hand or by playing a `Transcript`, which maps the recorded request ids to live ones. Its first run found a real bug: an agent whose adapter process died mid-turn never ended its session.
  - **Settled when built:** `mozaic test [extension folder]` (part of `mozaicd`'s `mozaic` command since 2026-11-10, when a second `mozaic` binary was found colliding with it) rebuilds the extensions with `scripts/build-wasm`, then runs that extension's `cargo test` with its ignored tests included. `mozaic test extensions/agent` runs the agent's unit and replay tests in about 3 s.
- **D102 (slice 2):** **The agent's adapter transcripts are recorded from the fake-API runs, and edge cases are cut or edited from those recordings.** `scripts/record-agent` reruns the fake-API tests with a recorder between the agent and the adapter, which writes every line in both directions. The adapter and Claude Code are real, so a transcript is what they actually send, the same on every run and free. When `scripts/fetch-agent` moves to a new pinned pair, recording again shows what the adapter changed as a diff. Live recordings with the test login (D93) can be added later for real model behavior.
- **D71 (revised in M3 slice 0):** **Git hook tiers with budgets that warn.** Every run prints its time against the budget. An over-budget run prints a warning, and the tier gets split, but the run never blocks a commit or push.
  | Tier | Hook | Budget | Runs |
  |---|---|---|---|
  | Fast | pre-commit | ≤ 15 s | Rust: format and clippy (`scripts/check-rust-fast`). TS: Biome on the changed files, typecheck, and unit tests |
  | Real | pre-push | ≤ 3 min | Everything above in full, properties at ~1,000 cases, real-system daemon tests, contract checks |

  - **Split on 2026-11-13:** the fast tier ran Cargo's tests too (`scripts/check-rust`), and a commit touching `mozaicd` took 11 to 27 minutes: a second, test-profile build of the workspace, 15 daemon test binaries that each link wasmtime, and every test and doctest. Rust tests and the WASM checks moved to pre-push, which already ran them in full. Whoever commits still runs the tests for what they changed first.
  - **Settled in M3 slice 0: tests that need a built fold run only in the real tier.** The fast tier still formats, lints, and unit-tests the fold crates natively. Building fixture folds for `wasm32-unknown-unknown` and every test that loads one waits for pre-push. Those tests are `#[ignore]`d with a reason, and the real tier builds the fixtures, then runs them with `--ignored`.

  The repo has a private GitHub remote (`autumn-air/mozaic`) so pre-push fires. The runner is **lefthook**: one committed `lefthook.yml`, parallel Rust and TS jobs, changed-file globs, `lefthook run <hook>` to run a tier by hand, and `LEFTHOOK=0` to skip one.
- **D93 (slice 2):** **Tests and probes that talk to real Claude use a separate Claude login** in `~/.config/mozaic/claude-test`, through `CLAUDE_CONFIG_DIR`. Claude Code needs a login, so the adapter can't run in a throwaway `HOME`, and with your real config every test turn landed in your real `~/.claude/projects` (A4.4). With its own folder, nothing a test does reaches your history or resume list, and your settings and MCP servers don't load in tests. You log in once (`CLAUDE_CONFIG_DIR=~/.config/mozaic/claude-test claude`, then `/login`), and a live test without that login fails saying so. Most agent tests replay recorded conversations instead and need no login. The test login's settings pin `permissions.defaultMode` to `default`, so Claude asks before every command and a test never lets one through: since 0.101.0 the adapter starts in `auto` when no mode is named, and Claude runs commands without asking.
  - **Settled in slice 2: the agent's real-tier tests run the real adapter and Claude Code against a fake Anthropic API** (`mozaic_testing::anthropic`). The fake scripts the model's replies, so a test drives a whole turn, a tool call, an ask, steering, and a provider's fallback with no login and no tokens, and with a fresh `HOME` and `CLAUDE_CONFIG_DIR` for Claude. `scripts/fetch-agent` installs the pinned pair (adapter 0.94.0, Claude Code 2.1.308) into `target/agent`. Asks are only ever rejected.
- **D103 (slice 2):** **Live tests run real Claude on demand and before tagging a milestone, never in the hooks.** `scripts/live-agent` checks the test login (D93) and stops saying how to make it, then drives the whole stack, the claude extension and your own `claude` included, through a few real turns on Haiku: a plain reply, an ask that's rejected, and a steer. Model output varies, so they check shape, not exact text. They sit behind the `live` feature, so the real tier's `--ignored` run skips them.
- **D72:** **Playwright runs rarely:** on demand (`mozaic e2e`) and as a required gate before tagging a milestone. Never in hooks. Property tests at ~10,000 cases run in the same gate.

## Proposed layers
| Layer | What | Tool |
|---|---|---|
| Folds | The D69 properties | Effect `Arbitrary`, proptest |
| Reactors | `mozaic test` | in-memory bus harness |
| Contracts | Breaking-WIT-change check, golden upcaster fixtures, recorded `claude-agent-acp` transcripts replayed on adapter upgrades | WIT diff, fixtures |
| Daemon, real system | Real PTYs and zsh: shell integration codes, kqueue events, ports, PTY holder survival | `cargo nextest` on macOS |
| Frontend units | Effect services with test Layers | `@effect/vitest` |
| End to end | Playwright drives Electron against a real daemon with a temporary HOME. Visual snapshots of kit nodes in Latte and Frappé, axe checks | Playwright |

- **D169 (2026-11-16):** **cargo-nextest runs the Rust tests.** Every test from every binary runs in one parallel pool instead of one binary after another, with each test in its own process. `.config/nextest.toml` holds the settings, including a slow-test timeout that ends a test stuck past it. Tests share one compiled-component cache (`MOZAIC_BUILT`'s `compiled/`), since the cache is keyed by the component's hash and the engine, so a daemon a test starts doesn't compile every extension again.
- **D178 (2026-11-17):** **Dev builds carry no debug info** (`[profile.dev] debug = false`). On macOS a dev build keeps its debug info in an object file per code chunk beside the binary in `target/debug/deps`, and cargo never removes old ones, so that folder grows with every rebuild until reading it stalls builds and tests. Panics still name their file and line; `CARGO_PROFILE_DEV_DEBUG=true` brings debug info back for a debugger session.

- **D252 (2026-11-23, Release 1):** **The gate is `scripts/e2e`: Playwright drives the See, Change, and Build flows through real Mozaic windows, then the property tests run at 10,000 cases.** D72 named it `mozaic e2e`; it's a script beside `scripts/test-rust` because it only works in a checkout, and the CLI is for extension authors anywhere. It builds the daemon and CLI, every extension into `target/e2e` (so a running Mozaic, which reloads `target/extensions`, isn't disturbed), the pinned agent pair, and the window, then runs `app/e2e/*.e2e.ts` with `@playwright/test`'s Electron driver, one flow at a time. Each window gets its own throwaway home, data, config, and cache folders, has the Welcome closed, and is cleaned up by `mozaic stop` and then ending whatever still names its folder, since terminal holders outlive the daemon by design and Playwright closing Electron doesn't stop the daemon. A button on a panel that isn't focused takes a click to focus it first, as it does for a person.
  - **See:** agent's page in Extensions: what it adds with its Settings, what it listens to, and what others can use.
  - **Change:** Customize… on `web`; `@` in the copy's terminal asks Claude, who asks to run a command, and Yes lets it rename the panel's menu entry and commit, which shows in ⌘P within 4 s of the save, the time printed (6 to 8 s when first measured, 2.4 s after D255); Mozaic ships a newer `web`, and Merge the shipped web with Claude takes it in; Offer web upstream opens a pull request; Reset web… brings the shipped one back.
  - **Build:** New extension… makes `pr-watch` from the sidebar-app template, it shows in Extensions, Test pr-watch reports Tests passed, and a second developer's profile installs it with `mozaic ext add file://…` and sees it in their Extensions.
  - **Doubles:** Claude Code and its adapter, pinned in `target/agent`, run for real against a scripted fake Anthropic API that answers by the prompt, with the test login's `defaultMode` set to ask, since Auto mode asks the API to judge each command; `npm` hands over the pinned adapter; `gh` answers with a pull request and its state, first on the login shell's PATH, which is the one the builder's commands get; the upstream is a shallow bare clone of the checkout, set as the builder's `upstream` setting, since `MOZAIC_UPSTREAM` in the window's environment doesn't reach those commands; and Mozaic shipping a newer version is a temporary SDK that links to the checkout's extensions except the one being changed, a copy the test edits, with the same change pushed to the upstream's main, as a real release would be, so the offer's patch applies there.
  - **Properties:** the wit-json encoding (TS), the wit-json contract (TS against Rust), the generated strategies, and the fold properties against built folds, all at `MOZAIC_PROPERTY_RUNS=10000`.
  - **Not yet:** D72's visual snapshots in Latte and Frappé and axe checks. The "another developer" is a second profile on the same Mac.

## Feedback log
- **2026-11-13: the fast tier split.** A commit's pre-commit hook ran for 27 minutes.
  > "why is it taking 11 minutes?????? thats sooo long wtf??"
  - D71 already said an over-budget tier gets split, and it had been over budget for days. Rust tests and WASM checks moved to pre-push; the warm Rust check now takes about 2.5 s.
- **M1 interview, 2026-11-03.** Properties first and `mozaic test` in the MVP accepted. Real-system tests:
  > "could we set up some git hooks here? Depending on how long they run, I imagine that before pushing would be good here"

  Playwright:
  > "I want playwrighrt tests to run a lot less infrequently"
- **M1 interview, 2026-11-03.** Tiers accepted; Playwright on demand and before milestones; a private GitHub remote created so pre-push fires.
- **M1 interview, 2026-11-03.** lefthook chosen over plain `.githooks` and husky.
- **M3 slice 0, 2026-11-03: D71 budgets warn instead of failing.** "Fail when over" and "fail except right after dependency changes" were both considered. A cold Cargo build after a dependency change would blow the 15 s budget with nothing wrong.
  - **How it's wired:** lefthook's `pre-commit` and `pre-push` each run `scripts/budget`, which times a custom lefthook hook (`fast` or `real`).
  - **Running a tier by hand:** `bun x lefthook run fast`, or `bun x lefthook run real`.
- **M3 slice 0, 2026-11-03: Effect's own property checker on the TS side.** Effect 4.1 has its own `Arbitrary` with `checkEffect`, shrinking, and replay. It's used in place of fast-check, and proptest stays on the Rust side.
- **M3 slice 0, 2026-11-05: tests that need a built fold run in the real tier.** A fold guest took 8.2 s to build cold, 0.05 s when nothing changed, and 0.2–1.1 s after an edit. Chosen over building it in the fast tier, where a fresh checkout's first commit would take about 11 of its 15 s, and over checking the `.wasm` into git, which adds a binary that changes with every edit to the fixture. The cost: a broken fold host shows up at push, not commit.
- **M3 slice 0, 2026-11-05: the fast tier ran 18–20 s on every commit, and the first build after each commit was slow too.** Apple's `git` sets `SDKROOT`, `CPATH`, and `LIBRARY_PATH` for hooks, and the `cc` crate's build scripts rerun when those change. So every commit rebuilt sqlite, wasmtime, and everything above them, and the next build from a shell without them rebuilt it all again. `scripts/budget` now unsets the three before running a tier, so hooks and shells share one build.
- **M3 slice 0, 2026-11-05: the generator writes proptest strategies.** Chosen over deriving proptest's `Arbitrary` on the generated types, which can't see WIT, so the encoding limits (finite floats, u64 as strings, base64 bytes) would need hand-written impls that could drift. Also chosen over generating events in TS and replaying them in Rust, where every run crosses a process boundary and failures can't shrink. Every generated value passes its validator, at 100 cases in the fast tier and 1,000 in the real tier.
- **Slice 0 cleanup, 2026-11-06: a refusal fails the D69 properties, like a trap.** The audit noted that "every sequence folds" failed on any refusal, stricter than this ADR's "no panic". Two options were offered, and Autumn chose to keep refusals as failures:
  - A refused event stops its stream until a new `folds.wasm` (ADR 0019), and odd orders do reach real logs after a crash, an upcast, or a reactor bug. A fold that refuses input it could see would stop a real stream.
  - **Chosen over counting only traps and checking that a refusal reproduces,** which would let a fold enforce rules by refusing, but would stop warning about folds that stop real streams on unexpected input.
- **Slice 0 cleanup, 2026-11-06: the D69 harness covers several streams, and each property is shown failing.** The audit found that random ids never repeated, so an exit almost never named a started block. Every property also used one stream and never closed it, and no broken fold proved the properties could fail.
  - **Strings and ids repeat:** a generated string comes half the time from `""`, `"a"`, and `"b"`, and a `u64` half the time from 0–7 (slice 1, for block ids, which are seqs), so ids collide and code that matches on them runs.
  - **Three streams:** events go to one of three streams, and the replay property snapshots and restores each one.
  - **A fourth property:** each stream folds the same beside the others as alone, and closing one stream forgets only that stream.
  - **Broken builds:** `fixtures/folds/blocks/broken` lists Cargo features that each break the fixture one way: a snapshot that forgets exit codes, a trap on an empty command, state shared across streams, and an upcaster that changes its answer. `scripts/build-folds` builds each into `target/folds/blocks-<feature>.wasm`, and a test checks that its property catches it.
  - Comparing states goes through snapshots, so a snapshot that drops data is caught by comparing query answers, not states.
- **Slice 2, 2026-11-06: D93, a separate Claude login for tests.** Pointing Claude Code at a fresh config folder showed "Not logged in", so separating test transcripts needs a login of its own. Three options were offered, and Autumn chose the test login:
  - **Chosen over your real `~/.claude`, cleaned up after each run,** which needs no setup, but has tests deleting things inside your real Claude folder, leaves leftovers when a run crashes, and starts your MCP servers for every test session.
  - **Chosen over your real `~/.claude`, left alone,** which needs nothing, but piles test sessions into your history and resume list.
- **Slice 2, 2026-11-09: D101, how `mozaic test` tests are written.** The agent's hardest cases (an adapter crash mid-turn, a failed `session/new`, a refused steer, a cancel with asks waiting) are hard to produce with the real adapter and easy with a scripted one. Three options were offered, and Autumn chose a Rust API now with scenario files on it later:
  - **Chosen over scenario files alone,** which any language could use and which recorded transcripts turn into almost as is, but which need a small language with partial matching and diffs, and can't hold logic.
  - **Chosen over a Rust API alone,** quickest and fully typed, but Rust-only, so `mozaic test` would only ever be `cargo test`.
- **Slice 2, 2026-11-09: D102, where adapter transcripts come from.** Three options were offered, and Autumn chose recording the fake-API runs:
  - **Chosen over recording live Claude with the test login,** the most realistic, but it costs tokens, its text differs every run, and an ask needs a person to answer.
  - **Chosen over writing transcripts by hand,** exact and free to make, but they drift from what the adapter really sends, so they'd be worthless as a contract.
- **Slice 2, 2026-11-09: D103, when live tests run.** Three options were offered, and Autumn chose on demand and before milestones:
  - **Chosen over the real tier whenever the test login exists,** which checks real Claude on every push, but adds 20 to 40 s and model nondeterminism to each one.
  - **Chosen over once a day on a schedule,** which catches upstream changes out of the way, but needs a scheduled job and somewhere to report failures.
- **2026-11-16: D169, nextest.** After a real-tier run took over ten minutes:
  > "10 minutes for tests??!? that's way too long"
  - Measured first. Running the 82 test binaries one after another took 354 s, compiling about 3 minutes when the package set changed, and doctests 22 s with no doctests in the repo. The slowest binaries were terminals (37 s), agent (30 s), zsh (20 s), replay (18 s), reactors (18 s), and daemon (16 s).
  - Three options were offered: cargo-nextest (recommended), a script that runs the binaries in parallel, or keeping `cargo test`. Autumn said:
    > "a"
  - **Chosen over a script,** which parallelizes binaries but not tests, so the slowest binary sets the floor, and which has no grouping or timing report.
  - **Chosen over `cargo test`,** whose run time stays the sum of every binary.
  - Under nextest, the daemon tests first hung: 18 daemons each compiled every extension at once, and some never finished shutting down. Alone or nine at a time they passed. Three changes made the run pass, twice in a row:
    - Tests share one compiled-component cache, and `scripts/test-rust` warms it with one daemon that loads every built extension (a test that the catalog lists them all) before the parallel run.
    - Tests that start a daemon or a real shell run four at a time (the `daemons` test group); the rest use every core.
    - Installing folds and starting a reactor get 10 s instead of 1 s. A busy machine took longer than 1 s to start the agent, which would also have stopped the daemon from starting during a big build.
  - The daemon tests that wait on a file watch or a reload poll occasionally miss their deadline with every core busy, and pass alone every time, so the `daemons` group retries a failed test twice; nextest marks one that passed on a retry as flaky, so it stays visible.
  - **Result:** all 567 tests in 71 s of running, 84 s for the real tier when nothing needs compiling, against about 11 minutes before. The slow-test timeout ends anything stuck past two minutes.
- **2026-11-17: D178, no debug info in dev.** A full run hadn't finished after an hour, and a commit's hook couldn't finish clippy in five minutes:
  > "for the love of god make these tests run quicker. Im tired of how slow it is."
  - Measured first. `target/debug/deps` held about 820,000 files (its size at about 32 bytes an entry), so listing it took minutes, cargo hung in a `stat` while linking, and one test crate took 27 minutes to compile. About 6,900 crate builds since 2026-11-03 had left about 120 files each; `mozaicd`'s debug map alone pointed at 1,858 `.rcgu.o` files.
    > "why are there so many files??????????"
  - Offered: no debug info in dev (recommended), or keeping it and sweeping old object files before each run. Autumn chose no debug info.
  - **Chosen over a sweep,** which leaves every link writing those files and the folder growing between sweeps.
  - **Result:** with the old folder moved aside, the daemon and CLI built in 49 s and every test in 158 s from cold. Warm runs took 107 s and 101 s, and a change to `mozaic-witgen`, which rebuilds every crate, 175 s. All 593 tests passed each time, and the folder stayed at about 2,000 entries.
  - `scripts/test-changed` came out of the same session: it runs the tests of the packages a change touches and of everything that depends on them. The pre-commit hook still checks the whole workspace, since a warm check redoes only what changed, and clippy on a subset re-checks everything on the next run.

