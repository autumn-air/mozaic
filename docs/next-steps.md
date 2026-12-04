# Next steps

Updated 2026-11-23.

## Release 1 ← start here

The plan is [release-1.md](release-1.md), the audit behind it is [audit-extensions.md](audit-extensions.md), and its decisions are D152–D167 and D168–D253 ([ADR 0026](decisions/0026-release-1-open-extensions.md), the gate in [ADR 0025](decisions/0025-testing-strategy.md)).

> "It doesn't mean really polished extensions. It means really polished flows around how to contribute to existing extensions, how to see what other extensions are doing, and how to build your own." (2026-11-13)

All eight slices are built: the doors, thin Change and Build, the templates, the extractions, sharing, the UI audit's fixes, and shipping. What each built and how it was checked is under Progress in `release-1.md`. `scripts/e2e` runs See, Change, and Build through real windows and the properties at 10,000 cases, in about 3 minutes (D252).

Left before Release 1 is done:

1. **The newcomer test.** A fresh Claude given only the guide built one in 3.5 minutes, and the guide now covers what it had to guess (D254). The invited developer's run is yours.
2. **Invite developers** to `autumn-air/mozaic` (yours; Claude can run `gh` with their usernames).
3. **Sign and notarize the DMG.** `scripts/package` signs once a Developer ID Application certificate is in the keychain and notarizes once `APPLE_KEYCHAIN_PROFILE` names a `notarytool` profile (D248).
4. **M3's last gate item:** the daily-use verdict, in `mvp-m3.md`.

## Before Release 1: a little of everything (done)

> "The goal is to get a little bit of everything working so I can start actually using Mozaic, and then I want to refine as I am using it." (2026-11-12)

Build a first working version of each, commit it, and move on. Follow-ups go on a list instead of being fixed on the spot.

1. ✅ A settings screen like VS Code's: first version built 2026-11-12 (`backlog.md` has the follow-ups)
2. ✅ Themes you can change: first version built 2026-11-12
3. ✅ A file explorer: first version built 2026-11-12, as a Files sidebar app
4. ✅ What to try: first version built 2026-11-12, the What's new sidebar app
5. Palette extras: ✅ Repeat and Prompts built 2026-11-12; extensions' own commands wait for an extension with a command worth offering
6. ✅ Source control: first version built 2026-11-12, a branch chip on each terminal from the new `mozaic:git` extension
7. ✅ Mozaic as an MCP server for its agents: first version built 2026-11-13, `mozaic mcp` with five tools (D146)
8. ✅ Containers: projects in Docker (D147) and Claude inside them (D148), built 2026-11-13; Apple's `container` is a follow-up

After those, or when they come up in use: ✅ the scratch pop-up (wider, menus not clipped to it) and ✅ the ⋮ block menu (Re-run, Copy command, Copy output, Ask Claude), both 2026-11-12; ✅ `?` search over commands and prompts (2026-11-12; searching inside output is a follow-up), Claude's plan in the sidebar, ✅ Detailed / Compact / Raw (2026-11-12; chapters, the time gutter, and Claude in Raw are follow-ups), ✅ auto-chapters (D150, 2026-11-13; branch and ticket breaks, Claude-written titles, and Save as skill… are follow-ups), ✅ chips for servers Claude starts (D145, 2026-11-12), and ✅ the Note and HTTP / JSON scratches (D151, 2026-11-13).


## Where things stand

- **M0 Discovery is done.** ADRs 0001–0014.
- **M1 Architecture is done.** ADRs 0015–0025 (D38–D72), indexed in `decisions/README.md`. The terminal engine is alacritty_terminal (D73, ADR 0017).
- **M2 Spike is done.** The stack is proven and the feel is acceptable. The verdict and findings are in `spike-m2.md`.
- **M3's MVP items are all built**, and its gate's end-to-end tests and 10,000-case properties pass (`scripts/e2e`, D252); the daily-use verdict is the last item.
- **Release 1's eight slices are built** (2026-11-13 to 11-23); what's left is at the top of this file.
- **M3 is planned** in `mvp-m3.md`, and the agent features are evaluated in `backlog.md` (D74).
- **M3 slice 0 is done** (2026-11-05). What was built is under slice 0's Progress in `mvp-m3.md`.
- **The slice 0 audit is done** (2026-11-05). It checked the code, the tests, and the decisions against each other. Four decisions came out of it, all recorded:
  - Consumers pull committed events from the log (ADR 0019).
  - Each request to a core crate returns a `Reply` (D76, ADR 0015).
  - Fold memory compacts at 75% of its cap, retries alone at the cap, and warns or errors when loading crosses either line (ADR 0019).
  - A content store for large write-once data, and extensions own the rest of their data (D77, ADR 0019).
- **Repo:** https://github.com/autumn-air/mozaic (private).
- **Mock:** `prototypes/mock/index.html`, with browser tests in `prototypes/mock/tests/`.
- **Milestones** (`milestones.md`): M1 Architecture → M2 Spike → **M3 MVP** → M4 Workspace model → M5 ccx + stack console port → M6 Shareable.

## Slice 2, Claude in the stream

Slice 2 is planned in `mvp-m3.md`. Started: reactors are inboxes (D86, ADR 0021), and probe P9 showed Claude's ACP SDK holding a conversation through one. Slice 2's open decisions are settled (D86–D94). Built: the generator writes reactors, the reactor host runs them, restarting one that crashes (D94), `mozaicd` loads every extension and runs its reactor with your login shell's environment, windows reach reactors through logged requests and replies (D88), Claude runs in a terminal through the agent and claude extensions (D95–D100), the window shows its turns with live text, tool rows, and asks, and `mozaic test` runs an extension's tests against its built component, with recorded adapter transcripts and on-demand live tests (D101–D103), and the feel-test items: a notification for a waiting approval, `clear` starting new sessions, `| @` sending a command's output (D104, D105), and extension settings, with the agent's "When the shell moves" first (D51, D106). Started the M3 agent features: ⌘. or a Stop button stops a turn (D107), and a session bar above the prompt sets the agent's mode, model, effort, and fast mode (D108). A context meter sits at its right end, and every part of the bar can be switched in settings (D109). Edits show as diffs, exact at approval and after (D110, D111), which completes the M3 agent features. Claude mode is its own input (D112). Hot reload is built: a changed build reloads in place, and each conversation resumes once its terminal is in a window, after a reload, crash, or restart (D57, D113, D114). That completes slice 2's build list. Slice 3 has started: workspaces and a canvas of terminal panels, saved in the log and restored (D115).

## In daily use: slice 1, one terminal stream

Every item on slice 1's build list is built: `mozaic-vt`, `mozaic-content`, the `mozaic:terminal` package and its built-in fold, block capture, the zsh integration, the `mozaic:window` protocol, `mozaicd` serving terminals, and the app running one terminal with blocks (`cd app && bun run start`). Slice 1 is done when you open Mozaic instead of the spike for terminal work. Known gaps are listed in `mvp-m3.md`.

The spike keeps running for daily trial (`spike/assembly/run.sh`) until slice 1 replaces it. `spike/` stays in the repo after that.

## Done: the slice 0 cleanup (2026-11-06)

The audit found that the fold host's live path could disagree with replaying the log, and a snapshot then kept the difference. The cleanup fixed that before `mozaicd` is built on top of it.

1. **Build the audit's decisions in the core crates.**
   - ✅ Pulling (2026-11-05): `Reader::since` reads across streams, `Log::on_commit` hooks hear each commit, and `Host::pull` delivers through the same code as catch-up. `Host::apply` and `FoldHost::apply` are gone, and `FoldHost` stops on an explicit message because its hook keeps the queue open. This fixed out-of-order delivery dropping events and a refused live upcast skipping its event.
   - ✅ `Reply` (2026-11-05): the new `mozaic-reply` crate wraps a `oneshot`, and every `Log` and `FoldHost` request returns one. `Answer::adapt` lets `append` reshape the writer's batch reply. Left for slice 1: the clippy ban on `Reply::wait` once `mozaicd` exists, and `Log::health`, which still waits up to its deadline. It moves with the health endpoint.
   - ✅ Memory (2026-11-05):
     - A cap trap is now `Failure::OverMemory`.
     - A call that hits the cap beside other streams drops the instance and reloads its stream alone. That covers catch-up, live delivery, snapshots, and queries.
     - A fold past 75% of its cap snapshots its streams and drops its instance, at most once a minute (`Settings::compact_percent`, `compact_every`).
     - Passing the mark sooner, or loading a stream alone past it, queues a `Notice::Warning`.
     - The fixture fold's test-only `hold <bytes>` command makes memory exact in tests.
2. **Fix the host bugs the decisions don't cover.**
   - ✅ An error partway through catch-up closes the stream in the guest, so the next read can't apply those events twice (2026-11-05). There's no test, because the reader and envelope errors that cause it can't be triggered from a test.
   - ✅ Failures no longer get lost (2026-11-05). The host queues a `Notice` for every stopped stream, `take_notices()` drains the queue, and `FoldHost` sends every notice on one channel. A failure found while answering a query is reported, and saving snapshots can't drop one. Still unreported: a restore that traps, which falls back to replay, and `close` errors.
   - ✅ A query that traps fails only that query, and the host remembers the failure by stream, query, and arguments until the stream folds a new event or the fold changes, so asking again doesn't rebuild the instance (2026-11-05).
   - ✅ The tick runs when it's due even while commands keep arriving, and the next tick is scheduled from when it ran, so a long stall doesn't cause a burst of ticks (2026-11-05).
   - ✅ `read_current` refuses an event from a package with no `folds.wasm` installed, instead of passing it along unconverted as current (2026-11-05; D47).
   - ✅ Tables count against the memory cap, and every memory in an instance adds up to one size (2026-11-05).
   - ✅ Each cache write gets its own temporary file, so racing installs all leave a loadable fold (2026-11-05). The gap between checking a file's hash and loading it stays. Loading the bytes that were checked lost `deserialize_file`'s copy-on-write mapping, and instantiation ran past a 1,000-fuel budget it used to fit. Anyone who can write to the cache can already change the app. Record this in ADR 0019 (step 5).
3. **Fix the encoding and generator bugs.**
   - ✅ Non-finite floats refuse to encode, and a generated `f64` is the checked `F64` (2026-11-06; ADR 0018).
   - ✅ u64 and s64 strings must be canonical decimals in both runtimes, with six new invalid cases (2026-11-06; ADR 0018).
   - ✅ The generator handles every name the audit found: casing that keeps uppercase words, Rust keywords through the 2024 edition, query parameters named like generated locals, fully named proptest items, and a clear refusal for type names the generated code uses (2026-11-06; ADR 0018).
4. **Add the missing tests.**
   - ✅ Catch-up failures (2026-11-06): a bad snapshot and a restore out of fuel both fall back to replay, catch-up takes a snapshot every N, and an upcast that fails stops the stream (covered since step 1).
   - ✅ A query that traps (step 2) and a snapshot that runs out of fuel, which stops its stream (2026-11-06). The fixture has no query that refuses.
   - ✅ Log writer (2026-11-06): a writer waiting on another connection's lock is Stuck, one that dies is Stopped and later appends fail, and appends that can't get the lock fail while the writer goes on. A batch that fails at commit, after its inserts worked, still has no test: nothing in a test makes a commit fail.
   - ✅ A log written at schema 1 upgrades, keeps its events, and takes snapshots (2026-11-06).
   - ✅ `FoldHost`'s tick fires while its queue stays busy, and failures arrive on its channel (step 2).
   - ✅ The D69 harness (2026-11-06; ADR 0025): generated strings repeat, events spread over three streams, a fourth property checks that streams fold and close independently, and four broken builds of the fixture prove each property can fail. Refusals still fail the properties, by decision.
5. ✅ **The stale docs are fixed** (2026-11-06).
   - ADR 0019 matches the code: the crash bound, the fold world, restore failures falling back to replay, lazy rebuilds after a trap, the memory cap in place of "a timeout", and `read_current`. It also records the cache's accepted check-then-load gap and ten decisions the code had made silently.
   - ADR 0018 says the envelope is Rust-only until slice 1. ADR 0025 names Effect's `Arbitrary` and says what the fast tier really runs.
   - mvp-m3 defers memory-cap layering and the default locations to slice 1, alongside fuel layering.
   - The test counts in mvp-m3's dated progress entries were right when they were written, so they stay as history.
   - `.DS_Store` is ignored and no longer tracked.

## Keeping the mock alive

- Edit `prototypes/mock/index.html` and republish to the same artifact after every small change.
- Run `prototypes/mock/tests/` (see its README) before publishing.
- Log decisions in the matching ADR with the comment quoted, and keep `decisions/README.md` in sync.
