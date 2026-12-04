# M3 MVP plan

Status: **accepted** 2026-11-03. The build shape, the slice order, and the scope were chosen in M3 planning (ADR 0014).

Pass condition (`milestones.md`): replace cmux for core work. Every MVP item works, and a stretch of daily use says Mozaic beats cmux.

- **Slices, not layers.** Each slice ends with an app you can use, beside cmux, for the work it covers. Daily use starts at slice 1, so the feel gets tested all the way through, not only at the end.
- **Real code from the first commit.** The spike was throwaway. M3 starts on the real layout with lefthook (ADR 0025). The spike keeps running until slice 1 replaces it. `spike/` stays in the repo after that (2026-11-06).
- **Each spike finding lands in the slice that uses it.** Each one is tagged with where it came from: P1.3 is probe P1's finding 3, and A2.1 is assembly step 2's finding 1 (`spike-m2.md`).
- **Each slice settles its open items when it starts,** as the M2 probes did.

## Scope

| MVP item | State after M2 | Slice |
|---|---|---|
| Free-form workspaces on a canvas (groups, tabs, list view), restored on relaunch | not started | 3 |
| Daemon-owned shells that survive quitting the app | they survive closing the window but die with the daemon | 1, 4 |
| The one stream: blocks, `@`, `?`, chapters, Detailed / Compact / Raw | blocks and `@` work | 1, 2, 6 |
| A markdown doc panel | one file in a fixed split | 3 |
| The command palette | not started | 5 |
| Notifications: rail badges, hover popovers, the Inbox | an OS notification for waiting approvals | 5 |

**Also in M3, from accepted decisions:** port chips (D68), `mozaic test` (D70), the lefthook tiers (D71), extension hot reload (D57), and the agent features the backlog marks yes (D74).

**Not in M3:**
- A completion popup drawn by the window, kept as a possible later feature (2026-11-06). Mozaic would collect zsh's candidates the way fzf-tab does and show them in a dropdown at the cursor, with descriptions, filtering, and clicks. Until then zsh draws its own menu in the live area. Putting the live area in a card like the blocks was tried and taken back out: it didn't feel right.
- The `/` menu, plan view, and hook output (D74, later).
- The git branch chip (D67), block threads, and ghost suggestions (ADR 0012).
- Home, the pool graph, and the wall (M4).
- The stack console (M5).
- The MCP server (D40).
- bash, fish, Powerlevel10k, and starship (P6.5).
- Blocks for nested shells and `ssh` (A2.6, P6.4).

## Slices

### 0 Foundation

There's no app to use yet, so keep this slice short.

- **Repo layout:** one Cargo workspace and one Bun workspace (D75; see "Proposed layout" below), plus lefthook with the fast and real tiers and their budgets (D71).
- **Event payloads cross the WASM boundary as JSON** in the D45 envelope, and capabilities stay typed (D44, revised). The daemon validates each emitted event against the emitter's WIT before logging it.
- **The WIT generator becomes a real crate,** taken from P3:
  - `serde_json/float_roundtrip`
  - the checked `F32` type
  - shortest-form f32 in TS
  - `%` for keywords used as names
  - base64 for `list<u8>`
  - the daemon and Rust guests share the generated Rust types, and wit-bindgen covers only world functions and capabilities (ADR 0018). The fast tier checks that `mozaic-wit-json` builds for both guest targets.
- **Event log:**
  - SQLite storage
  - event versions and upcasters from the very first event (D47)
  - snapshots
  - a health endpoint (A3.4)
  - **performance tests for the commit wait:** delivery waits for each event's commit (ADR 0019), so measure append-to-delivery latency for each durability setting, both one event at a time and in bursts, and with a reader replaying at the same time
- **Fold host:**
  - folds built for `wasm32-unknown-unknown`, then wrapped as components (P5.1)
  - folds compiled once at install into a `.cwasm` cache keyed by component hash, wasmtime version, and engine settings, and loaded with `deserialize_file` (ADR 0019)
  - a memory cap per fold instance (256 MB by default, layered like fuel), and a soft global cap (512 MB) that unloads the least recently used folds (ADR 0019)
  - fuel set before every call, with no epoch deadline for folds (P5.3, ADR 0019): 100 million per apply or query and 1 billion per snapshot or restore by default. Extension declarations and user settings layer on top once `mozaic.toml` loading and settings exist.
  - state stays inside the fold instance and is serialized only at snapshots (P5.5)
  - typed queries from `interface queries`, generated like requests (ADR 0019)
  - the facts each fold folds, from `interface folds`, with a generated dispatch that needs a handler for each (ADR 0019)
  - folds load on a stream's first query and unload after an idle limit (5 minutes to start), tested with a fake clock (ADR 0019)
- **The D69 properties,** run on the generated arbitraries.

**Progress:**
- **The slice 0 audit and cleanup are done** (2026-11-06). The audit checked the code, tests, and decisions against each other. Its decisions and fixes are in `next-steps.md` and the ADRs they name: consumers pull from the log, requests return a `Reply`, memory compacts and retries alone, D77's content store, and the host, encoding, generator, and test fixes.
- **The repo layout and lefthook are done** (2026-11-03). P3's generator is now `mozaic-witgen`. Its prelude became shared runtimes (`mozaic-wit-json` and `@mozaic/wit-json`), and its checks are tests in both tiers.
- **`F32` keeps rounding on encode** (2026-11-03; ADR 0018). A TS `f32` field accepts any finite number, and encoding rounds it to f32. A test pins this behavior, and the property test checks that re-encoding gives the same JSON.
- **`list<u8>` is padded standard base64** (2026-11-04; ADR 0018). Both sides reject non-canonical input: missing padding, nonzero trailing bits, the URL alphabet, and whitespace.
- **Validation on emit is built** (2026-11-04; ADR 0018). `mozaic_witgen::Validator` rejects all 25 invalid cases with a path, and accepts every random event TS generates in the contract check.
- **The generator reads `facts` and `requests`** (2026-11-04; ADR 0018). Output is one file per package. Requests become payload and reply types, events carry their `TYPE`, and `mozaic_witgen::Catalog` gives the daemon a validator per event type.
- **The generator reads `wit/history/`** (2026-11-04; ADR 0018). A changed event becomes a method on a generated `Upcasters` trait, so a guest without the upcaster doesn't compile, and a generated `upcast` runs the steps in order.
- **The daemon is a synchronous core with an async edge** (2026-11-04; D76, ADR 0015). `mozaic-log` and the fold host are plain synchronous crates, each on its own thread, and the log uses rusqlite.
- **Snapshots are taken every N events, plus on clean shutdown** (2026-11-04; D49, ADR 0019). N starts at 500 per stream and fold.
- **`mozaic-log` is built** (2026-11-04; ADR 0019). It has the tables and migrations, a writer thread that stamps and commits whatever is queued, readers on their own connections, snapshots, the health check, and the clippy ban on raw reads. It commits with `fullfsync`, so events survive a power loss, at about 3 ms per commit. `append_all` commits a run of events at once. 21 tests cover it.
- **A fold keeps each stream's state inside its instance** (2026-11-05; D49, ADR 0019). One instance per fold serves all its streams, and state crosses into the host only at snapshots and restores.
- **State is read through typed queries** (2026-11-05; D49, ADR 0019). An extension declares them in `interface queries`, and P8 measured them at 0.6–6 µs per read at any state size.
- **The generator reads `queries` and `folds`** (2026-11-05; ADR 0019). A query becomes args and reply types with its `TYPE`, `Catalog` validates both and lists the facts each fold folds, and TS gets a `queries` map. Changing or removing a query is refused for now, and so is folding another package's facts.
- **Slice 0 is done** (2026-11-05). The blocks fixture fold passes the three D69 properties at 1,000 cases each, through `mozaic-fold-test`. The real tier takes 14 s of its 3 minutes, and the fast tier about 6 s of its 15. The pieces that need the daemon move to slice 1: validating emitted events before logging, the health endpoint, fuel budgets and memory caps from `mozaic.toml` and settings, and the default data and cache locations.
- **The D69 properties are a harness** (2026-11-05; ADR 0025). `mozaic_fold_test::Subject` wraps a built fold, and three checks run on generated facts and queries:
  - a snapshot at any point plus the rest equals a full replay, in state and in every query's answer
  - every sequence folds, and every query answers, with no refusal or trap
  - every old-version event upcasts the same way twice, passes the current validator, and folds
  
  Run first on the original fixture, all three caught `block-exited` being refused for a block that never started, and shrank it to one event. The fixture now ignores those, and tests that need a refusal or a trap ask for one with `refuse` or `trap` as the command.
- **The generator writes proptest strategies** (2026-11-05; D69). Each package gets `{stem}_strategies.rs`: a strategy per WIT type, `any_fact`, `any_folded`, `any_query`, and `any_old_fact` across history versions. Every generated value passes its validator, at 100 cases in the fast tier and 1,000 in the real tier.
- **`FoldHost` puts the host on its own thread** (2026-11-05; D76). Commands go over a channel like `mozaic-log`'s writer. It ticks once a minute on a deadline, so steady traffic can't delay unloading, sends failures from ticks on a channel, and snapshots every loaded stream when dropped.
- **The fold host runs streams** (2026-11-05; ADR 0019). `Host` loads a stream on its first query, restores the snapshot, and catches up on the fold's types from the log, upcasting old events. Live events reach only loaded streams, and an event already caught up isn't applied twice. A stream is snapshotted every N events, unloaded with a snapshot after the idle limit, and unloaded with its whole fold, least recently read first, when the global cap is passed, except for folds read in the last minute. A failed event stops its stream with `FoldFailed`, a trap drops the instance so the other streams rebuild from the log, and new budgets retry a stopped stream. `CurrentEvent` is made only by upcasting a stored row. 13 tests load the real blocks fold.
- **`mozaic-host` loads folds** (2026-11-05; ADR 0019). `Cache` compiles a fold once into a `.cwasm` keyed by its hash and wasmtime's compatibility hash, refuses any import, and checks the file's hash before loading. `Loaded` sets fuel before every call and caps memory per instance. A guest error comes back as `Refused`, and a trap as `Trapped`, after which the instance refuses every call.
- **The fold world and a fixture fold are built** (2026-11-05; ADR 0019, 0025). `wit/fold.wit` exports `apply`, `query`, `snapshot`, `restore`, `close`, and `upcast`. `mozaic_fold::fold!(Blocks, blocks)` wires a generated `Fold` to it. `fixtures/folds/blocks` builds to a 136 KB component with no imports, in the real tier. Every versioned package with events now gets `upcast`, even before it has history.
- **The generator writes each package's `Fold` trait** (2026-11-05; ADR 0019). It has one handler per folded fact, taking an `Event<Fact>` with the envelope, and one method per query. Generated `apply` and `query` functions route by `type` and name, and `mozaic_wit_json::Event` parses the envelope.
- **Folds are compiled once at install and cached on disk** (2026-11-05; D49, ADR 0019). Loading a cached `.cwasm` takes 0.06–0.13 ms, against 4–21 ms to compile.
- **Memory has a hard cap per fold and a soft cap for all folds** (2026-11-05; D49, ADR 0019). Going over the global cap unloads the least recently used folds and never fails anything.
- **Fuel budgets are layered** (2026-11-05; D49, ADR 0019): the user's setting, then the extension's declaration, then the default. The default comes first.
- **Fuel alone limits a fold's work** (2026-11-05; D49, ADR 0019). It's deterministic, so a stopped stream stops the same way on every replay. P8 measured it at about 20% on heavy work.
- **A failed event stops that stream in that fold** (2026-11-05; D49, ADR 0019). Its queries return `fold-failed` until a new `folds.wasm` loads, and a trap rebuilds the fold's other streams on a fresh instance.
- **A fold lists the facts it folds in `interface folds`** (2026-11-05; D49, ADR 0019). The host passes only those, and a listed fact without a handler doesn't compile.
- **A fold sees one stream at a time** (2026-11-05; D49, ADR 0019). A view across streams, like the inbox, has a reactor that copies facts into a stream of its own.
- **Folds load on first read and unload when idle** (2026-11-05; D49, ADR 0019). Nothing loads at startup, a loaded stream applies events as they commit, and a stream idle for 5 minutes is snapshotted and closed.
- **The log's design is settled** (2026-11-04; ADR 0019): one `events` table and one snapshot per stream and fold, with a single writer that stamps and commits each event before delivery. Upcasting happens in the daemon, enforced by a `CurrentEvent` type and a clippy ban on raw reads.
- **Events are marked by interface, and versioned by package** (2026-11-04; D45, D47). Records in `interface facts` are facts, functions in `interface requests` are requests, and the envelope's `version` is the WIT package version. Past versions are kept in `wit/history/`, and a changed event needs an upcaster.

**Done when:** the hooks run inside their budgets, and a fixture fold passes the D69 properties.

### 1 One terminal stream

Replaces the spike for plain terminal work.

- **The VT crate, from P1 and P4:**
  - the frame encoder diffs rows itself (P1.1)
  - style-run frames (P4.1)
  - the daemon answers terminal queries (P1.3)
  - dirty rows are snapshotted under the lock and encoded outside it (P4.4)
  - the three frame-pacing fixes (P4.3)
- **The content store** (D77, ADR 0019), with tunable retention for block output.
- **Blocks:**
  - output is captured in the PTY reader when `133;D` arrives (A2.1)
  - line ids stay stable past the scrollback cap (P1.6)
  - marks are exact because the byte stream is split at each OSC (P1.4), and this is checked inside a synchronized update (BSU/ESU)
- **zsh integration, from P6:**
  - `133;A` lives in `PS1` (P1.2)
  - `PROMPT_EOL_MARK=''` becomes a setting (P6.2)
  - `TERM_PROGRAM=Mozaic`
  - a restarted shell starts in its last directory
- **The daemon outlives the window.** Attaching is the grid's current frame plus live queries (D79), through one code path (A3.3). Session facts live in events (A3.2).
- **Frontend: React with Effect Atom** (D84).
  - The live canvas:
    - fills the whole canvas on every resize (A2.3)
    - selection and copy
    - the scrollback viewport
    - wide characters and emoji
    - resize under load
    - Option-key composition (P4.6)
  - Fixes:
    - the partial prompt redraw after a reattach (A3.5): a reattach now gets the whole screen in its first frame
    - the `[hidden]` rule (A2.4): moot, since React leaves out what isn't shown
- **Every real-system test gets a throwaway `HOME`** and the history check (P6.1, A2.5).
- **Keep `spike/`** (2026-11-06). It stays in the repo after slice 1 replaces it for daily use.

**Progress:**
- **`mozaic-vt` is built** (2026-11-06; D73, ADR 0017). A pure engine with no PTY: bytes in; marks, query replies, and frames out.
  - Marks are exact, including inside synchronized updates, which the engine takes over so `mozaicd` can hold frames until one ends (P1.4).
  - Line ids stay stable after scrollback fills (P1.6).
  - `snapshot()` copies damaged rows under the lock, and the `FrameEncoder` diffs them and packs style runs outside it (P1.1, P4.1, P4.4).
  - Terminal queries are answered with a settable palette (P1.3).
  - Keys and mouse are encoded behind Mozaic's own `Mode`.
  - 41 tests, plus a property test that every frame decodes to itself.
- **The `mozaic:terminal` package and its built-in fold are built** (2026-11-06; D78, ADR 0017). `wit/terminal.wit` has sessions, the cwd, and blocks whose output is paged content references, plus queries for the current session, its last blocks, and one block. `crates/mozaic-terminal` generates the types at build time. `extensions/terminal` is the fold: a new block, session, or shell exit closes a block whose finish never came, and queries answer for the current session while older sessions' blocks stay in state. It passes the D69 properties at 1,000 cases. `scripts/build-folds` (renamed from `build-fixture-folds`) builds it into `target/extensions/terminal/folds.wasm`.
- **`mozaicd` serves terminals** (2026-11-06; D76, D79–D82):
  - **Startup:** it takes its data, cache, built-in, and shell folders from the environment, with defaults that work for dev builds. It makes the data folder 0700, refuses to start while another daemon answers, and replaces a socket a crashed daemon left.
  - **The socket:** it listens at mode 0600 and speaks the `mozaic:window` protocol: health, live queries, opening terminals, attaching for frames, keys, text and bracketed paste, mouse, resize, reading block output (which refreshes its age), and stop.
  - **Facts:** every fact is validated against the catalog before it's logged.
  - **Terminals:** each one has a reader thread that feeds the VT engine and capture, an input thread for PTY writes, and a frame task that sends each attached window only changed rows every 16 ms and holds frames during synchronized updates. A reopened terminal starts in its last folder (D64).
  - **Clippy** bans `Reply::wait`, `wait_timeout`, and `Log::health` inside the crate.
  - **Settings** (D83): it reads `~/.config/mozaic/settings.toml` (or `$MOZAIC_CONFIG_DIR`) and rereads it within a second of a change. Fold budgets layer as your setting, then the extension's `mozaic.toml`, then the default, and a fuel or memory failure says which one set its budget. A file that won't parse keeps the last good settings and tells every window why. Block-output retention is swept hourly, and new shells honor `keep-prompt-eol-mark`.
  - **Tests:** 8 daemon tests and 3 end-to-end tests through the socket on your real shell in a throwaway `HOME`.
- **The zsh integration is in `shell/zsh/`** (2026-11-06; P1.2, P6). It's the spike's, minus slice 2's `@`, `clear`, and `mz open`. `133;A` and `B` live in `PS1`, `633;E` and `133;C` come from `preexec`, and `133;D` and the cwd come from `precmd`. `PROMPT_EOL_MARK` is cleared unless `MOZAIC_KEEP_PROMPT_EOL_MARK` is set, which the setting will drive. Four real-shell tests run in the real tier on your config in a throwaway `HOME`: blocks on top of it, a nested zsh loading your own config, the shell matching a plain one (the prompt, aliases, functions, `PATH`, options, key bindings, `HISTFILE`, your hooks, and the environment), and the real `~/.zsh_history` and `~/.z` staying untouched.
- **Block capture is built** (2026-11-06; A2.1). `mozaic_terminal::capture` turns marks into the cwd and block starts and finishes. At a finish it reads the block's rows from the grid as styled lines, dropping trailing blanks and keeping the wrap flag, and counts lines that already left scrollback as dropped. `pages` splits output into JSON Lines pages of 1,000 for the content store. It's behind a `capture` feature, so the WebAssembly fold doesn't pull in the VT engine.
- **The app runs a terminal** (2026-11-06; D80, D82, D84). `app/` is Electron with a React and Effect Atom window, built by `bun run build`, which runs the React Compiler as a Babel pass inside `bun build`.
  - **Main** starts `mozaicd` detached when nothing answers on the socket, with its output in `~/Library/Logs/Mozaic/mozaicd.log`, and says where that log is if the daemon never answers. Each page load gets its own socket connection, relayed to the window over a `MessagePort`. The window's browser profile lives in the data folder's `window/`, so a run with `MOZAIC_DATA_DIR` set touches nothing else.
  - **The window** opens a terminal sized to fit, remembers its stream so a reload or relaunch reattaches to the same shell, and draws frames on a Canvas 2D grid: colors, bold, italic, dim, inverse, underline, wide characters, combining marks, emoji, and the alternate screen, which covers the stream until the program exits. Typing goes through a hidden text field, so composition and paste work, and keys still reach the shell after a click elsewhere. Named keys, function keys, and Control combinations go through the daemon's key encoding, and the line-editing keys match Ghostty's macOS defaults: ⌘⌫ deletes to the start of the line, ⌘← and ⌘→ go to its start and end, and ⌥← and ⌥→ move by word. Dragging selects in the grid, a double-click picks a word and a triple-click a row, and ⌘C copies it.
  - **The mouse in programs:** a program that asks for the mouse gets clicks, drags, motion, and the wheel, and Shift selects locally instead. In a full-screen program like `less`, the wheel scrolls it with arrow keys. A program that exits without turning mouse reporting off leaves it on at the prompt, as in other terminals.
  - **Errors and resizes:** a daemon error says which request failed when it belongs to one (`error(problem)` with an optional id), and a window fails only that request. When the width changes, the terminal re-wraps lines and the prompt's line is lost, so the whole screen shows until the next prompt rather than cutting off a running command.
  - **Losing the daemon:** a window whose daemon stops shows "mozaicd stopped · Reconnect" in place of the prompt. Reconnect starts the daemon if needed and reattaches (D82).
  - **Problems:** a settings file that won't parse, and fold notices for this stream, show above the prompt with a Dismiss button, and a long error's excerpt under its first line. A problems panel will likely replace this as Mozaic grows toward an IDE (D83).
  - **Older blocks:** scrolling near the top loads 100 more blocks at a time, and coming back to the bottom drops back to the latest 100, so a long history is only re-sent while you browse it.
  - **Checked under load and composition:** ten resizes during a 3-million-line flood left no errors and a correct screen, and a simulated dead-key accent (Option+e, then e) sends one é (P4.6).
  - **Scrolling:** the stream stays at the bottom while you're there, and sending a command with Enter jumps back to it. Typing elsewhere leaves the view where it is, because the hidden text field sits outside the scrolling area. There's no scrollbar.
  - **Blocks** (D85): each frame says which row the latest prompt starts on, and the grid draws only from there down. Finished commands come from the `last-blocks` live query (the latest 100) as blocks above it: the command, folder, duration, and how it ended, with output read from the content store only while a block is open. Blocks reach back to the last `clear`, across shell restarts, with a divider saying when the shell restarted (`mozaic:terminal` 0.3.0). The latest three blocks with output stay open, and a block you open or close keeps that choice. Soft-wrapped rows join into one line and rewrap to the window. A header shows the command in the colors it was drawn in (`mozaic:terminal` 0.2.0, with 0.1.0 kept in `wit/history/` and its blocks upcast to plain), and hovering over it shows a small copy icon right after the command.
  - **Types** come from the WIT: `app/src/generated` is checked in, and a `mozaicd` test fails when it drifts. A `mozaic-vt` test writes a real encoded frame to `app/test/fixtures/frame.json`, and the TS decoder must read it the same way.
  - **Tests:** 34 vitest tests cover the frame decoder, screen model, colors, keys, block output, the connection and its live queries, the relay, and starting the daemon. Runs on your shell in a throwaway `HOME` checked typing, Control-C, resizing, reloading, relaunching onto the running daemon, blocks, clicking and selecting in them, long output, and `less`.
- **`mozaic-content` is built** (2026-11-06; D77, ADR 0019). `content.sqlite` with its own writer: `put` stores bytes once by hash, readers fetch ranges with incremental blob reads, `touch` refreshes a row's age at most hourly, and `sweep` deletes a kind by age since last read, then by size, least recently read first.

**Settled when slice 1 started (2026-11-06):** block state is a built-in fold (D78), windows read state through live queries (D79), block output lives in the content store (D77), and type-ahead echo stays in blocks, as in every terminal, until daily use says otherwise (A2.2; ADR 0012).

**Still to do:**
- A selection across a soft-wrapped row copies it as two lines, because frames don't carry the wrap flag.
- Commands typed faster than zsh redraws (type-ahead) get plain headers, because the screen doesn't show them as typed when they start.

**Done when:** you open Mozaic instead of the spike for terminal work.

### 2 Claude in the stream

- **The agent extension** (a WASM reactor and ACP client) **plus the claude provider** (D50):
  - the ACP crate is pinned (P2.2)
  - WASI pollables replace the 20 ms poll loop (P2.5)
- **A session starts when you type `@` at the start of a line** (D91; revises A4.2's "when a stream opens"), so it's ready by Enter, and terminals where you never ask Claude cost nothing.
- **Turns survive a reattach and a daemon restart,** because `agent-turn-started` and progress are logged (A4.3).
- **Everything the feel test added:**
  - inline asks, with an approval bar that never hides
  - a notification when an approval is waiting
  - Explain mode
  - `| @`
  - `clear` starts new sessions
  - the D51 context note and its setting
  - Markdown and syntax highlighting
- **The M3 agent features:**
  - ⌘. stops a turn (D107)
  - one picker for modes and model/effort/fast (P2.4)
  - the context meter
  - edits shown as diffs (the kit's `diff` node and ACP `fs/*`)
- **`mozaic test`** (D70), used first on the agent extension, and recorded `claude-agent-acp` transcripts as contract tests (ADR 0025).
- **Hot reload** (D57):
  - reactors are swapped in place
  - fold state is rebuilt from the log
  - `frontend.js` is imported again
  - WIT importers are checked again

**Progress:**
- **Reactors are inboxes** (2026-11-06; D86, ADR 0021). Everything reaches a reactor as a message, including "that finished", and the daemon owns the processes it starts.
- **A reactor lists the facts it hears in `interface reacts`** (2026-11-06; D87, ADR 0019), including facts from other packages, which the generator has to learn.
- **The shell and windows reach a reactor through requests** (2026-11-06; D88, ADR 0018): `@` prompts, permission answers, and cancels are logged D45 requests, answered with logged replies.
- **What takes time is a Mozaic import shaped for the inbox; instant things are standard WASI** (2026-11-06; D89, ADR 0021). The agent starts with `spawn`, `write`, `kill`, `set-timer`, `emit`, `reply`, queries, and WASI files.
- **Processes a reactor starts get a fresh login shell's environment** (2026-11-06; D90, ADR 0021), resolved once when the daemon starts, so Mozaic launched from the Dock still finds `node`.
- **A terminal's agent session starts when you type `@`** (2026-11-06; D91, ADR 0020), not when the terminal opens, since a session costs about 750 MB.
- **Each terminal's agent session gets its own adapter process** (2026-11-06; D92, ADR 0020), as each Claude in cmux is its own process.
- **Tests that talk to real Claude use a separate login** (2026-11-06; D93, ADR 0025), so their transcripts never reach your real `~/.claude`.
- **The generator writes reactors** (2026-11-06; D87, D88). A package loads with the other packages in its folder, so `interface reacts` can hear their facts. The generator writes a `Reactor` trait with a handler per heard fact and per request, and a `react` function that routes to them, and the catalog lists what a reactor hears. A two-package fixture tests it, with five tests.
- **The reactor world and guest library are built** (2026-11-06; D86, D89). `wit/reactor.wit` exports `handle(message)` and imports `spawn`, `write`, `kill`, `set-timer`, `emit`, and `query`. `crates/mozaic-reactor` grew out of P9's executor: process handles that read and split lines, `sleep`, a task spawner that works while tasks run, a typed `emit`, and a `reactor!` macro that routes events through the generated `react`. `fixtures/reactors/echo` hears the terminal's `block-started`, echoes the command through a process, and emits twice around a timer. It builds to 156 KB, and `scripts/build-wasm` (renamed from `build-folds`) builds it. An extension's WIT loads beside the repo's `wit/`, and a `use` of another package names its version (`mozaic:terminal/facts@0.3.0`), as WIT requires.
- **A reactor that crashes restarts fresh, up to three times in five minutes** (2026-11-06; D94, ADR 0021). Its processes are killed, and the fresh instance's first message says why, so it can close out what was in flight.
- **The reactor host is built** (2026-11-06; D86, D87, D89, D94). A thread in `mozaic-host`, like the fold host. After each commit it reads the facts its reactors hear, upcasts each through the fold host, and calls `handle` with fresh fuel. Process output and exits come back from a reader thread per process, and timers from a deadline queue. `emit` takes only the reactor's own package's facts, runs the daemon's check, and logs them with `caused_by`; `query` asks the fold host. Processes start with the environment the daemon sets (D90) plus `spawn`'s overrides, and a reactor's stderr and its processes' go to a log file per extension. A reactor may import only `mozaic:reactor` and WASI. Six real-tier tests drive the echo fixture: a fact in, a process, a timer, and two facts out; a refused fact; a restart; a crash and a stop each killing processes; and the stop after three crashes.
- **`mozaicd` runs reactors** (2026-11-06; D53, D86–D90, D94). The daemon loads every extension in its built-ins folder the same way, the terminal included: the manifest, `folds.wasm`, `reactor.wasm` when there is one, and the one package in `wit/`, parsed beside the other extensions' packages so `use` resolves. Facts the daemon emits and facts a reactor emits pass the same check against that package's WIT. A reactor's facts rerun the watches on their stream, as the daemon's own do (D79). At start, the daemon runs your login shell once in the background (D90) and gives its environment to the reactor host, which holds deliveries until then, so nothing logged meanwhile is missed. A shell that fails or takes over 10 s leaves reactors the daemon's own environment, with a problem above the prompt. Reactor crashes and stops show above the prompt like fold notices, whose `fold` field is now `package`. Stopping the daemon kills every process its reactors started. `scripts/build-wasm` assembles each extension, fixtures under `target/fixtures/extensions/`, and `fixtures/extensions/echo` is one crate that builds both its folds and its reactor. Three real-tier daemon tests: a window watching echo's query sees a process run with the login shell's `HOME`, and a fact logged after its block finished; a crash reaches the window; and a held process dies with the daemon.
  - Not yet: a reactor's fuel is the fold default (100 million per call), not a setting. A problem raised before any window connects, like the login shell timing out at start, only reaches `mozaicd`'s stderr.
- **Requests reach reactors end to end** (2026-11-09; D88, ADR 0018). A window sends `request` and hears `replied` with the same id. The reactor host checks the payload against the package's WIT, logs the request with `mozaic:window` as its source, and delivers it in log order. The generated handler returns `Answer::Now(reply)` or `Answer::Later(within)`, and a later answer goes through the new `reply` import. Replies are logged as `<request>#reply`, caused by the request. The daemon writes a `failed` reply when the handler errs, gives an invalid answer, crashes, or runs past its `within`, when the reactor stops for good, and, for requests a stopped daemon left waiting, when the reactor next starts. The log gained indexes by type and by cause (schema 3) for that sweep. `fixtures/extensions/echo` answers `shout` now and `delayed` later. Eight real-tier host tests and one daemon test cover replies now and later, refusals, errors, crashes, deadlines, a refused late reply, a refused reply from the reactor, and the sweep.
  - Not yet: a window shows a waiting request (step 5). A reactor isn't told when its request's time runs out; its late reply is refused.
- **Claude runs in a terminal** (2026-11-09; D91, D95–D100, ADR 0020). Typing `@` at the start of a line starts the terminal's agent session, and Enter sends the line as a prompt; zsh sends both through OSC 6973, and the daemon passes them to `mozaic:agent` as requests from `mozaic:terminal` with the shell's folder.
  - **The agent extension** (`extensions/agent`, `wit/agent.wit`) is an ACP client per terminal on the official crate, built for wasm only so its `preserve_order` JSON never reaches the daemon's canonical log. It logs the session, each turn's text in 200 ms batches and at each boundary, tool calls with their input and output in the content store, asks that wait for `answer-ask`, steering for an `@` sent mid-turn, and a 30 s start deadline. A failed start logs `session-failed`, and the provider's fallback is retried. Its fold answers `current-provider`, `current-session`, and `last-turns`.
  - **The claude extension** (`extensions/claude`) reacts to `provider-wanted`: it finds your `claude` and `node` through the login shell (skipping cmux's wrapper), installs the newest `claude-agent-acp` built for your Claude's version or older into its cache folder, and logs `provider-ready` when the command changes. A failed start gets the same adapter with its bundled Claude.
  - **Reactors gained** their folders as WASI variables (D98), `interface logs` for another package's facts (D97), and `put-content` (D77).
  - **Tests:** six real-tier tests run the real adapter and Claude Code against a fake Anthropic API (`mozaic_testing::anthropic`): a turn with a tool, an ask that's rejected, steering, a fallback, an `@` line typed into zsh, and the claude extension matching, installing, and reusing an adapter through a fake `npm`. `scripts/fetch-agent` installs the pinned pair.
  - All the M3 agent features from the evaluation are built. A turn running when the daemon stops is closed out only when that terminal's next session starts. Each new session runs the claude extension's probe, so an updated Claude is noticed at the next `@`.
- **The window shows turns** (2026-11-09; D95, ADR 0009, ADR 0012). Turns sit among blocks in log order and follow the same rule: the latest three stay open, a running turn starts open, and a turn waiting on an ask can't be collapsed. A shell divider goes wherever the shell changed, placing each turn under the shell it ran in.
  - Text renders as Markdown with highlighted code (WIT included), sanitized by DOMPurify and inserted as nodes. While a turn runs, its text grows from live `text-streamed` pieces past what's logged.
  - A run of tool calls shows the latest and folds the rest behind "Show N earlier tool calls". Each row titles itself with its Explain sentence or its raw command (a titlebar toggle, kept per window), opens to its Command or Input and Output read from the content store (Bash output from `_meta.terminal_output`), and notes Allowed, Rejected, or Cancelled.
  - An ask sits in an approval bar attached under its tool row, outside the part that opens and closes, and answers with `answer-ask`. Links open in the browser, and the window refuses any other navigation.
  - Checked by hand in an isolated window against the fake API: a turn with a tool, an ask rejected, the Raw toggle, and text streaming mid-turn.
  - **The session bar** (D108): the prompt sits in a card, and once the terminal has an agent session, a row above the prompt in that card shows each option the agent offers (Claude's Mode, Model, Effort, Fast mode) as a menu with the agent's descriptions, or a toggle. Picking one sends `set-option`, and the bar follows `options-changed` (`mozaic:agent` 0.4.0). Tested by parsing and fold tests, a replay test that sets an option and sees an update arrive between turns, and label tests; checked by hand in an isolated window (picking Haiku dropped Fast mode, as the adapter offers it only for some models).
  - **Diffs** (D110, D111): an edit's tool row shows its file, `+N −M`, and the diff, with real line numbers both when Claude asks to make it (the agent reads the file and applies the planned edit) and after it runs (Claude's `structuredPatch`). Anything else falls back to the standard diff, without line numbers. Unified by default, `diff-view = "split"` for side by side, with syntax colors and folded unchanged lines (`mozaic:agent` 0.6.0). Tested by patch-building tests, two replay tests from a new `edit-ask` recording (the fallback, and a finished edit's own patch), a real-tier test that the approval carries the exact patch and that a rejection leaves the file, and window parsing tests; checked by hand in an isolated window, unified and split. The fake API now gives each tool call its own id.
  - **The context meter** (D109): the right end of the bar shows a small bar and token counts ("180k / 1M"), with the exact count, percent left, and cost on hover, yellow at a fifth left and red at a tenth. Usage is logged as `usage-changed` and kept on the session. Every part, and every option in the bar (`hidden-options`), can be switched in `settings.toml`; windows read an extension's settings through the new `watch-settings` message, answered again on each change. Tested by usage parsing and fold tests, a replay test of a recorded turn's usage and cost, a daemon test of `watch-settings` before and after a settings change, and meter tests; checked by hand with Fast mode hidden and every part shown.
  - **Hot reload** (D57, D113, D114): the daemon reloads an extension when its build changes (checked every second, after a second of quiet). A fold rebuilds from the log, and a reactor swaps: its old processes stop, its waiting requests fail with "was reloaded", and windows hear `restarted`. A build that fails to load changes nothing and says why. The agent resumes each open conversation with `session/resume` once its terminal is in a window, after a reload, a crash, or a daemon restart, and sets its mode and options back. Checked by host, daemon, and real-adapter tests (the resumed Claude answers from the earlier turn) and in an isolated window through a rebuild and a daemon restart. Not yet: `frontend.js` and `mozaic ext link`.
  - **Claude mode** (D112): `@` at an empty shell prompt swaps the input row for an "@ Claude" field that stays until Esc or Backspace, with ⇧⏎ for new lines and ↑/↓ for earlier prompts. zsh reports an empty input and frames carry it, so `@` elsewhere stays text. Checked in a real zsh (empty, typed, ⌃C, running) and in an isolated window against the fake API.
  - **Inline code** gets syntax colors in the turn's language: the files it touched, else its code blocks, else a confident guess; paths stay plain (ADR 0009). ⌘ shortcuts no longer pull focus into the terminal's hidden input, which had stopped ⌘C from copying a selection.
  - **Stopping a turn** (D107): a running turn shows a Stop button beside its status, and ⌘. presses it. Both send `cancel`; a waiting ask is answered as cancelled and the turn ends `cancelled`. Checked by hand in an isolated window against the fake API.
- **`mozaic test` and live tests** (2026-11-09; D101–D103, ADR 0025).
  - **`mozaic test [extension folder]`** rebuilds the extensions and runs that extension's `cargo test`, ignored tests included. Its harness, `mozaic-test`, runs an extension through the daemon's own `Core` with a `Processes` seam, so `spawn` starts scripted processes. A test sends requests and facts with the generated types and reads what was logged, sent live, and folded.
  - **Adapter transcripts** are recorded from the fake-API runs by `scripts/record-agent`, with paths, ids, and times made stable, so recording again after a pinned-pair bump gives a readable diff. Seven agent replay tests run in about 3 s: a turn, an ask, a steer, and four edge cases cut from the recordings (an adapter that dies mid-turn, a refused session, a refused steer, a cancel with an ask waiting). They found that a dead adapter left its session open forever.
  - **Live tests** (`scripts/live-agent`) run real Claude on Haiku through the whole stack with the test login: a plain reply, an ask that's rejected, and a steer. They run on demand and before tagging a milestone, behind the `live` feature.
  - Not yet: the live tests haven't run, because the test login isn't set up. Scenario files wait for a non-Rust extension, and the 30 s start deadline still has no test, since the harness has no virtual time.
- **The feel-test items** (2026-11-09; ADR 0007, ADR 0009, ADR 0012, D51, D104–D106).
  - **An approval notification:** an ask waiting while the window isn't focused shows a macOS notification and bounces the Dock, and clicking the notification brings the window forward.
  - **`clear` starts new sessions.** zsh sends a `clear` typed at the prompt as OSC 6973 instead of running it, and the daemon logs a `cleared` terminal session. The window shows blocks and turns only from there, under a "Cleared" divider. The agent reacts to that session (`interface reacts` naming `mozaic:terminal`'s fact) by ending the terminal's Claude session, so the next `@` opens a fresh one. A WIT file now loads only the packages it uses, so `wit/history/` still loads when a newer package uses the current terminal.
  - **`| @` sends a command's output to Claude** (D104, D105). zsh runs `command | @ question` as `command` alone, keeps the full line in history and in the block header, and sends the question from `preexec` as OSC 6973 `agent-next`. When that block finishes, the daemon stores its first 10 KB and last 40 KB as plain text under `block-output` and sends `prompt` with an attachment. The agent reads it through the new `read-content` import, gives Claude the question, the command, its exit code, and the output in a fence the output can't close, and the turn notes "told the agent: the output of `command` (exit N, M lines, K cut)" (`mozaic:agent` 0.3.0).
  - **Tests:** VT tests for both signals, a capture test, excerpt tests, agent replay tests (a clear with an ask waiting, then a fresh session; a piped prompt), two real-shell daemon tests (`clear`, and a pipe that runs without its `| @` and keeps the full line in history), an end-to-end pipe whose output reaches the fake API, a host test for `read-content`, and window tests. Both checked by hand in an isolated window against the fake API. `mozaic-test` gained `Rig::put` and `Player::sent`.
  - **Extensions have settings** (D106), and the agent's `when-shell-moves` is the first (D51): `note` by default, `stay-put` for no note, or `new-session` for a fresh session in the new folder. Write it as `[extensions."dev.mozaic.agent"]` in `settings.toml`; a value that doesn't fit shows above the prompt and the default stays. Tested by generator tests, a layering test, a daemon test of the problems, and three agent replay tests, one per value. `mozaic-test` gained `Rig::with_settings`.
  - Not yet: the note names only the folder, not the branch, and there's no settings screen.
- **Probe P9 passed** (2026-11-06; `spike/p9-inbox`, run with `./run.sh`). Claude's ACP SDK, unmodified, held a real conversation with `claude-agent-acp` 0.100.0 through an inbox: `handle(message)` plus `spawn`, `write`, and `emit` imports, on a guest executor that runs its tasks until they all wait.
  - The session was ready 0.98 s after start, and "pong" came back in 1.16 s.
  - Three idle seconds delivered no messages, so nothing polls while nothing happens (P2.5's 20 ms loop is gone).
  - A cancel sent at the second turn's first words ended it `cancelled` 12 ms later, so one reactor waits on Claude and on your keys at once.
  - 40 calls: events took 0.3 ms on average, and output 0.5 ms on average and 8 ms at most, using at most 18 million fuel.
  - One idle session held about 750 MB: the adapter 130 MB, Claude Code 462 MB, and the MCP server your config starts for each session, 159 MB here.
  - The second turn's first words came 35 s after the prompt, while the adapter sent nothing at all, so the wait was upstream, likely thinking that isn't streamed.
  - The probe starts the adapter with a clean environment, so Claude Code's own variables and messaging socket don't leak into it. It never answers a permission request: its prompts need no tools, and an ask would stop it.

**Settled when slice 2 started (2026-11-06):** reactors are inboxes (D86) that list the facts they hear (D87) and are reached through requests (D88); what takes time is a Mozaic import and instant things are WASI (D89); processes get a login shell's environment (D90); a terminal's agent session starts when you type `@` (D91) in its own adapter process (D92); and tests that talk to real Claude use a separate login (D93, settling A4.4).

**Done when:** your Claude work happens in Mozaic, not in Claude Code's TUI.

### 3 Workspaces, many panels, restore

The first slice that can replace cmux for a whole day.

- **The panel pool** (D20), with workspaces as saved arrangements.
- **The rail,** with glyph tiles (D28), plus groups, tabs, and a list view.
- **The canvas layout provider,** with tiling as an action (D9).
- **The doc panel becomes a piece on the canvas:**
  - FSEvents to watch several files (A5.1)
  - sanitized Markdown
  - a decision on relative images and file links (A5.2)
  - `mz open`
- **Restore on relaunch,** from the log.

**Progress:**
- **Workspaces and a canvas, kept thin** (2026-11-10; D115, ADR 0004). `mozaic:workspace` keeps the panel pool: workspaces with a glyph and color, the panels in each, and the last one opened. `mozaic:canvas` keeps where each workspace's panels and camera sit. Both are extensions the window changes through requests. The window has a rail of workspaces (create, rename by double-clicking the name, switch) and a canvas per workspace: drag empty space with the left or middle button, or scroll, to pan (a steady distance per wheel event), ⌘-scroll or pinch to zoom around the cursor, zoom controls in the tab strip, right-click for a new terminal, drag a header or an unfocused panel to move it, the corner to resize. Panels are inert until clicked, and keys, copying, and ⌘. go only to the focused one. A reload brings back each workspace's panels and camera. Checked by fold and daemon tests and in an isolated window.
  - **Rails** (D116): thin icon rails on the left and right, and the title bar as the top row. The left rail's button opens and closes the workspaces tab, and the title bar holds the Explain toggle.
  - A workspace with one terminal opens with it focused.
  - **Closing a panel** (D118): × takes it out of the workspace and ends its terminal unless another workspace has it, asking first when a command is running. A terminal that ends, by × or `exit`, ends the Claude session in it.
  - **Tabs** (ADR 0004): ⤢ or double-clicking a panel's title opens it full-size as a tab beside the Canvas tab, and Tile tabs ▾ lays the panel tabs out one at a time, side by side, 2 × 2, or main + stack. Kept in the log and restored.
  - **Panel types are open** (D119): a panel's kind names its extension, and the window draws each through a registry by kind.
  - **File panels** (D120): right-click → Open file…. Markdown reads rendered with a Read/Edit switch, other files open in the CodeMirror editor, ⌘S saves, a change on disk reloads, and unsaved edits are kept across views and asked about on close.
  - **Opening files beside** (D120): `mozaic open <file>` in a Mozaic terminal opens it beside that terminal, and a local link in a rendered doc opens beside the doc.
  - **Opening files from Claude** (D121): in Claude's answers, a Markdown link to a local file, a path written as code (`src/app.rs:48` goes to the line), and the file names on a tool row open the file beside the terminal. Each is a setting under `[extensions."dev.mozaic.agent".open-files]`, all on by default. A file already open in the workspace is gone to instead, in its tab or brought into view on the canvas, and ⌘-click opens a second panel; doc links and `mozaic open` go to it too. Checked by unit tests and in an isolated window with each switch on and off, in tabs and on the canvas.
  - **Groups** (D122, as the mock has them): ⌘-drag a box over panels to group them, or over a group to add to it. A dashed frame in the group's color moves all its panels by its header, folds to a chip, renames on double-click, and takes Rename, Collapse, a color, and Unlink from its right-click menu. A group left with one panel dissolves, and using a group's header brings its panels to the front. **Canvas | List** switches each workspace's first tab to a list of groups and their panels, where dragging a row regroups it and double-clicking opens tabs. Kept in the log (`mozaic:workspace` 0.3.0, `mozaic:canvas` 0.4.0). Checked by fold, reactor, and daemon tests and in an isolated window.
  - **Panels that belong to a terminal** (D123–D125): a file opened beside a terminal links to it, and selecting text in it offers Tell Claude… (a box on the panel), Add to that terminal's prompt (a chip), and Ask about this; **@** in its header does the whole file. A ▾ names where it goes and re-links it. Prompts carry excerpts (`mozaic:agent` 0.8.0), and links live in the pool (`mozaic:workspace` 0.4.0). Checked by agent replay, fold, daemon, and window tests, and in an isolated window against the fake API.
  - **Right-click on text** (D126, D129): Mozaic's own menu with Cut, Copy, Paste, Select All, and on a file selection an Agent submenu (Prompt…, Add as context, Ask about this, Send to). The prompt box can float where you were or dock as a footer, and the selection bar can be turned on (D127, `panel-feedback` settings).
  - **Right sidebar** (D128, D129): the right rail's button shows a sidebar of sections. Its first, Ask Claude, is the default home for the agent's actions: a composer for one terminal with excerpt cards, a field, and Send, which Prompt…, Add as context, Ask about this, and @ all open. Checked in an isolated window against the fake API: both excerpts and the canned question reached Claude, and Copy and Paste worked from the menu.
  - **Include panel…** (D130): the canvas's right-click menu opens a picker of panels in other workspaces, Shared first and then By workspace, with search. Picking one adds the same panel here at the click point. Checked by pool tests and in an isolated window, across a reload.
  - **What adding a panel does** (D131): `new-panel` for terminals and files is `always-new` (default), `new-or-existing` (the include picker first, with + New), or `one-shared` (go to it, include it, or make the first; one per file for files). Checked by pool tests and in an isolated window with each value, switched live.
  - **Panel types…** (D131, D83): the canvas menu's dialog sets `new-panel` per type, and the window saves it through the daemon, which keeps your comments and order in `settings.toml`. Checked by settings and daemon tests and in an isolated window.
  - **Copy as context** (D132): the Agent submenu is Prompt… and Copy as context, which pastes into a Claude prompt as that file's lines. After Send, the composer offers Show terminal and Open as tab. Checked by excerpt and menu tests and in an isolated window.
  - **Floating view controls:** Canvas | List at the workspace's top left, zoom at the canvas's bottom right, fixed in place.
  - **A panel's ⋮** (D133): Open as tab, Collapse or Expand, and Unlink, also on a right-click of the title bar. A collapsed panel shows only its title bar and stays that way across a reload (`mozaic:canvas` 0.5.0). Checked by fold, daemon, and canvas tests and in an isolated window.
  - **FSEvents** (A5.1): reactors watch files with `watch` and `unwatch` and hear `changed` (D89), and the file extension uses it in place of its one-second check, so a change on disk shows in about 12 ms, atomic saves included. Checked by an FSEvents test and a daemon test that fails if a change takes 300 ms.
  - **Images in a doc** (D134, A5.2): a rendered doc shows its local images, read by the file extension into the content store and read back by the window as bytes. Checked by file and daemon tests and in an isolated window with a PNG, an SVG, and a missing image.
  - **Layout files** (D62): right-click a workspace for Save as template…, and + → From a template… opens one as a new workspace, with its glyph, color, terminals in their folders running their `run` commands, files, groups, places, folds, and view. The files are `.toml` in `workspaces/` beside the settings. Checked by template, workspace, terminal, and window tests, and in an isolated window by saving one, editing it by hand, and opening it.
  - **Suggested groups** (D135): a pill above ungrouped panels that belong together (terminals in one folder, a file and the terminal it opened from) offers Group or Not now; `suggest-groups` turns it off. Checked by suggestion tests and in an isolated window, across a reload and with the setting switched live.
  - **Tab tiling settings:** Tile tabs ▾ → Tiling settings… sets the gap and the main + stack split (`tile-gap`, `main-share`), saved to `settings.toml`. Panel types… and Tab tiling share one settings dialog. Checked by tiling tests and in an isolated window.
  - **Sidebar apps** (D136): each app has a right-rail button that opens and closes it, open apps stack in one scrolling column, and Claude is an app with its own logo (open questions above the composer). Kept in the log by the canvas layout. Checked by app tests and in an isolated window, including @ opening Claude.
  - **Extension apps** (D117): an extension declares a `[[section]]` in `mozaic.toml` and gets a right-rail button and a sidebar app drawn from its query's `mozaic:ui` blocks (rows with status dots, text, headings, action buttons that call it). The daemon checks the shape when the extension loads. Checked by daemon, extension, and section tests and in an isolated window.
  - **Stream spacing:** `spacing` in the terminal extension's settings is `compact` (default: flat blocks, a hairline between them, a small indent, borderless code) or `roomy` (the cards). Checked in an isolated window, switched live.
  - **Extension builder** (D137, D139): `mozaic:devtools` is a sidebar app of features for making extensions. Installed lists every loaded extension and what it declares, from the daemon's `mozaic:catalog/extensions-loaded` fact. Build runs `build` in your `checkout` and shows the last build. Checked by catalog and devtools tests, a daemon test, and in an isolated window with a passing and a failing build and the installed list.
  - **Arranging rail buttons** (D117, D140): drag a button along its rail or across to the other one, or right-click it to move or hide it, or right-click a rail for Rail buttons…; saved as `left-rail`, `right-rail`, and `hidden-apps` in the canvas extension's settings. Both sidebars hold apps in their rail's order, and Workspaces is an app on the left. Menus opened by right-click stay inside the window. Checked by app and drag tests and in an isolated window.
  - **The top rail** (D142): the title bar holds rail buttons like the side rails, and a button can be an action: Scratch opens the picker, and Explain tool calls switches tool rows. Checked by app tests and in an isolated window.
  - **Arranging workspaces** (D140): drag a workspace up or down the list, or right-click it for Move up and Move down, kept in the log by `mozaic:workspace` 0.6.0. Checked by fold and daemon tests and in an isolated window.
  - **Scratch** (D21, D141): ⌘P or the top rail's Scratch button opens a picker of scratch kinds and recent scratches, and a pop-up showing the scratch's own terminal, a warm shell or its Claude field, closed with Esc or kept in the workspace. Kinds come from extensions' `[[scratch]]`, and `mozaic:scratch` keeps open and recent scratches in the log. Checked by scratch fold, window, and daemon tests, and in an isolated window.
  - Not yet: the Note and HTTP / JSON scratch kinds; Updates, with slice 5's attention; Home and the pool graph (M4). plan.md is in the backlog, and the stack section was dropped (2026-11-11).

**Open:**
- ~~Do layout files (D62) land here or later?~~ Here (2026-11-11).

**Done when:** a normal day's cmux workspaces run in Mozaic.

### 4 Survival

- **The PTY holder** (D63): shells stay alive, and their output is buffered while `mozaicd` is down.
- **After a reboot** (D64):
  - shells respawn in their last cwd under a "restarted" divider
  - long-running commands get Re-run instead of running again on their own
- **Agent resume, restore only:** each stream's Claude session comes back through `session/resume` (D74).

**Progress:**
- **The PTY holder** (D63, D143, 2026-11-12): each shell runs under its own `mozaic-pty` process, so restarting or killing `mozaicd` no longer ends shells; reopening a terminal reattaches to it. Checked by protocol, holder, and capture tests, and a real-shell daemon test that sets a variable, restarts the daemon, and reads it back.
- **Re-run after a reboot** (D64, 2026-11-12): a command cut off when its shell restarted or ended shows "didn't finish" with Re-run instead of running again. Checked by a fold test and in an isolated window by killing a running `sleep`'s holder, as a reboot would.

**Done when:** your work is intact after both `kill -9 mozaicd` and a reboot.

### 5 Palette and attention

- **The command palette,** fed by the contribution registry (D58). It grows from the scratch picker on ⌘P (D141) rather than becoming a second picker.
- **Attention (D14):**
  - keyed signals
  - rail badges
  - hover popovers
  - the Inbox
  - OS notifications
- **Port chips,** from process observation (D65, D68).

**Progress:**
- **The command palette, first part** (2026-11-12): ⌘P, or the top rail's Scratch button, opens one palette: New scratch and Recent scratches (D141), Workspaces (open one, a new one, or one from a template), the panels in this workspace (⏎ shows one, ⇧⏎ opens it as a tab), Sidebar apps to show or hide, and Actions such as Explain tool calls. Typing filters every group. Checked by palette tests and in an isolated window by switching workspaces and opening a panel as a tab.
  - The settings dialogs, Panel types…, Tab tiling…, and Rail buttons…, are in the palette's Actions too, and open from one place whichever menu asks for them.
  - Not yet: extensions' own commands through the contribution registry (D58).
  - **Repeat and Prompts** (2026-11-12): with a terminal in front, the palette lists its recent distinct commands under Repeat, which types one into the shell again, and your recent Claude prompts under Prompts, which asks one again. Checked by a palette test and in an isolated window by repeating `sleep 2`.
- **Attention** (D14, D144, 2026-11-12): extensions raise keyed signals through `mozaic:attention`, after reactors gained requests between extensions. The top rail's Inbox shows what's waiting by workspace, workspace rows show counts with a hover list, new signals post a macOS notification, and the Updates app lists what finished. Claude's approvals and long terminal commands raise them. Checked by attention, agent, signal, and host tests, and in an isolated window with a passing and a failing command.
  - The Inbox leaves out signals on panels already in front of you and counts them in one line, as the mock does. In front means the tiled tabs when a tab is open, and every panel in the workspace when the canvas or list is showing. Badges and the hover list still count them. Checked by tab and signal tests, and in an isolated window by switching between a terminal's tab and a doc's.
- **Port chips** (D65, D68, 2026-11-12): a server started in a terminal shows as a chip under its input, with its process name and port. Clicking it opens `localhost:<port>`, and Stop ends that process. Checked by scanner and fold tests, and in an isolated window by starting `python3 -m http.server` and stopping it from the chip.

**Done when:** any workspace, panel, or action is one palette search away, and you never miss a waiting agent.

### 6 Stream polish

- Auto-chapters: ✅ built 2026-11-13 (D150)
- Detailed / Compact / Raw
- `?` search
- the ⋮ block menu: copy, re-run, pipe, send

**Settled by D150:** where chapters break, and what a collapsed chapter shows.

**Done when:** every MVP item works.

## M3 gate

1. Playwright end to end, plus the property tests at about 10,000 cases (D72). Done in Release 1 (D252): `scripts/e2e`.
2. Daily use without cmux for core work. The verdict goes in this file, as M2's did.

## Layout

Each directory is created by the slice that first needs it. The ones marked "later" don't exist yet.

```
Cargo.toml              Cargo workspace (spike/ excluded)
package.json            Bun workspace
lefthook.yml            fast and real tiers (D71)
crates/
  mozaic-wit-json/      Rust side of the WIT-JSON encoding: U64, S64, F32, Bytes, WitResult, Fact, Request
  mozaic-witgen/        WIT → Rust and Effect Schema, plus the event catalog and validators the daemon uses
  mozaic-fold/          guest runtime for folds: the fold world's bindings, per-stream state, and `fold!`
  mozaic-fold-test/     the D69 properties for any built fold, on generated strategies
  mozaic-reply/         Reply: the handle each request to a core crate returns, waited on or awaited (D76)
  mozaic-log/           SQLite event log and snapshots behind one writer thread
  mozaic-content/       the content store (D77): content.sqlite, write-once bytes by hash, range reads, retention sweeps
  mozaic-terminal/      the mozaic:terminal package's generated types (from wit/terminal.wit, by build.rs), shared by mozaicd and the built-in fold
  mozaic-window/        the mozaic:window protocol's generated types (from wit/window.wit), for mozaicd and its clients (D81)
  mozaic-host/          wasmtime host: the .cwasm cache, loaded folds with fuel and memory caps, and the reactor host
  mozaicd/              the daemon: the socket (D80), live queries (D79), terminal sessions, frames, and the content store's reads
  mozaic-testing/       test-only helpers: a throwaway HOME and the real history check
  mozaic-vt/            VtEngine on alacritty: the OSC pre-parser, stable line ids, query replies, run-encoded frames, keys, mouse
  mozaic-pty-holder/    later, slice 4 (D63)
  mozaic/               later: CLI for test, open, ext link
packages/
  wit-json/             TS side of the WIT-JSON encoding (@mozaic/wit-json)
scripts/                budget timer, wit-json contract check
extensions/             built-in extensions: terminal's folds.wasm (D78) now; agent and claude in slice 2
wit/                    the mozaic:* packages, starting with fold.wit (the fold world)
fixtures/folds/         folds the host tests load, built by scripts/build-wasm in the real tier
fixtures/extensions/    extensions the tests load, built by scripts/build-wasm into target/fixtures/extensions/
app/                    later, slice 1: Electron + Effect, built with Bun
shell/zsh/              the zsh integration: .zshenv hands ZDOTDIR back to the user's config, and mozaic-integration.zsh adds the marks
```
