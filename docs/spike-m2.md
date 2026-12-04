# M2 spike plan

Pass condition (`milestones.md`): a thin app runs one live stream (blocks, @ with one Claude turn) and one markdown panel, and it feels better than cmux.

- **Throwaway.** Code lives in `spike/` and is deleted after M2. What survives is this file's findings and any ADR changes.
- **Riskiest first.** Each probe answers one unknown in isolation. Assembly starts only once the probes pass or have a fallback.
- Out of scope: the PTY holder, restore, hot reload, lefthook, the output kit beyond one block.

## Probes, riskiest first

| # | Unknown | Pass | Fallback |
|---|---|---|---|
| P1 ✅ | **alacritty_terminal + our additions** (D73): drive a PTY running zsh; `vte` pre-parser for OSC 133/633/7; frames from damage tracking; legacy key and SGR mouse encoding | zsh and vim run correctly; prompt marks land on the right rows as block boundaries | — |
| P2 ✅ | **ACP from a WASM component** (D52): the Rust `agent-client-protocol` crate on `wasm32-wasip2`, talking to `claude-agent-acp` through host-provided stdio | One Claude turn streams; one permission request is answered; ~~one `terminal/*` command is served~~ the agent's shell output streams back as terminal events (the adapter never calls `terminal/*`) | The host provides the ACP client as a capability |
| P3 ✅ | **WIT → Effect Schema** (D44): a generator on `wit-parser` for records, variants, enums, options, results, and lists. WIT has no standard JSON encoding, so the spike defines Mozaic's | A fixture event serialized in Rust decodes in Effect and round-trips back | Hand-written Effect Schemas for the spike; generator in M3 |
| P4 ✅ | **Grid frames at 60 fps** (D48): binary frame encoding in Rust, decoding and rendering in Electron (canvas or WebGL) | `htop` and `cat` of a big file show no visible jank | Coarser frames, or WebGL if canvas fails |
| P5 ✅ | **wasmtime components**: a reactor world with imports and a folds world with none (D49) | A fold provably can't import `spawn`; one fact folds into state | — |
| P6 ✅ | **zsh auto-inject** (D66): own `ZDOTDIR` that loads your real config | Your prompt, aliases, and plugins work, and OSC 133/7 are emitted | Source the script manually |

## Assembly, after the probes

1. ✅ P1 + P4: a live terminal in an Electron window.
2. ✅ + P6 + P1's marks: blocks in one stream.
3. ✅ + P3 + P5: the event log in SQLite, one fold, and a snapshot on attach.
4. ✅ + P2: `@` sends one Claude turn, which renders as a block.
5. ✅ One markdown panel.
6. **Feel test:** a day of real work beside cmux. Write the verdict here.

## Toolchain

Missing on this machine as of 2026-11-03: Rust (`rustup`) and `wasm-tools`. No Zig needed. Present: Node 24, Bun 1.4.

## Findings

### P1 passed (2026-11-03)

`spike/p1-vt`: alacritty_terminal 0.26 + portable-pty 0.9, about 1,200 lines including tests. 33 tests: 23 unit tests (keys, mouse, OSC parsing, blocks, frames) and 10 that drive a real zsh. Stable across 5 runs, clippy clean.

What the real-zsh tests prove:
- A command becomes one block with its command text, output lines, cwd, and exit code (0, 1, 3, and 130 after ⌃C).
- Prompt marks land on the row where the prompt is drawn, including after output with no trailing newline and after 100 lines scroll into history.
- Command text survives `;`, quotes, and backslashes.
- An empty Enter makes no block.
- vim runs on the alternate screen, turns on application cursor mode, and takes our encoded Left arrow. Leaving it restores the shell, and its block ends with exit 0.
- Frames round-trip through the binary encoding and carry only the changed rows.

Findings for M3:
1. **alacritty's damage tracking is only a hint.** Any clear-to-end-of-screen marks the whole screen damaged, and zsh's line editor sends one at every prompt. The frame encoder keeps the rows it last sent and sends only rows that really changed.
2. **The prompt-start mark (OSC 133;A) has to live in `PS1`, not `precmd`.** zsh's `PROMPT_SP` runs between them and can move to a new line. Set `PROMPT_EOL_MARK=''` so zsh's inverse `%` isn't drawn into output; Mozaic shows "no trailing newline" itself.
3. **The daemon has to answer terminal queries** (device attributes, cursor position, color requests), or apps like vim stall. alacritty hands these over as events; the session writes them back to the PTY.
4. **Splitting the byte stream at each OSC gives exact mark positions.** Untested caveat: inside a synchronized update (BSU/ESU), alacritty buffers output, so a mark's cursor position could be stale.
5. **Uncompressed frames are 14 bytes per cell:** a full 80×24 screen is about 27 KB, and 200×50 is about 140 KB. P4 needs style runs or compression.
6. **Absolute line numbers shift once scrollback hits its cap** (10,000 lines). Not handled. M3 needs stable line ids for blocks.
7. Mouse encoding is unit-tested only. No real app has driven it yet.

### P2 passed (2026-11-03)

`spike/p2-acp`: a WASM guest running the ACP client, a wasmtime host, and `@agentclientprotocol/claude-agent-acp` 0.100.0. About 320 lines. Two real Claude turns (Haiku), 7–8 s each.

What it proves:
- **The Rust ACP SDK runs inside a WASM component, unmodified.** `agent-client-protocol` 5.0 builds for `wasm32-wasip2` and is designed for embedders that bring their own runtime. The component is 2.2 MB, imports only basic WASI plus our two interfaces, and instantiates in 70–85 ms. ADR 0020's spike question is answered: the client lives in the extension, not the host.
- **Streaming works.** Message chunks, tool calls, usage, session info, and the final prompt response all arrive through the guest as typed values (29 messages in, 5 out for one turn).
- **Permissions work from inside WASM.** `touch` triggered `session/request_permission` with options `allow-once` and `reject`. The guest asked the host over the bus, answered `allow-once`, and the file was created.
- **A run-loop of about 15 lines is enough.** It polls the connection future with a no-op waker and blocks in a host `wait-for-input(20 ms)` call between polls.

Findings for M3:
1. **Claude never calls `terminal/*`.** Claude Code runs its own Bash. A client opts in with `_meta.terminal_output: true` and then gets `terminal_info`, `terminal_output { data }`, and `terminal_exit { exit_code }` on tool calls. That's enough to render agent commands as blocks with exit codes, but **Mozaic can't sync cwd and env per turn the way D51 assumed.** Cwd is fixed at `session/new`, and env at adapter spawn. D51 is revised (ADR 0020): a context note on the next `@`, as a setting.
2. **The ACP Rust crate moves fast:** 5.0 by November 2026, after 1.0 in June. Pin it, and keep `mozaic:agent` between it and everything else (D52).
3. **Read-only commands (`echo`, `date`) never ask permission.** That's Claude Code's built-in safe list, not a Mozaic setting.
4. **The adapter reads your Claude Code settings.** The turn ran on Haiku. Mozaic can choose the model and mode through the session's `configOptions`.
5. **The 20 ms poll loop adds idle wakeups.** M3 should move to WASI pollables or WASIp3 async.
6. Creating a session takes about 2.5 s before the first token. Mozaic should create one ahead of the first `@`.

### P3 passed (2026-11-03)

`spike/p3-wit`, run with `./run.sh`: a 380-line generator on `wit-parser` 0.263 turns one WIT file (87 lines, 15 types covering every shape) into Rust serde types and Effect 4.1 Schemas. The generated TS typechecks under `strict`.

What it proves:
- **Rust's hand-written fixture decodes in Effect and re-encodes identically.** Rust then decodes TS's output to exactly the original values.
- **Both sides reject the same 17 invalid inputs:** u64 as a number, overflow, negative u64, s32 overflow, a missing flag, an unknown tag, a missing field, an extra field, a wrongly cased enum, a null list, a two-character char, a u8 over 255, NaN as a string, an f32 out of range, a short tuple, a wrong payload type, and a lone surrogate.
- **Property test, both directions.** Effect's `Arbitrary` generates values straight from the generated schemas (all 7 event variants). TS → Rust → TS leaves 5,000 events and 1,500 replies over 5 seeds **byte-identical**. D69's "free generators from WIT" holds.

**Mozaic's WIT-JSON encoding, v0:**
| WIT | JSON | Rust | Effect |
|---|---|---|---|
| record | object, camelCase keys, every key present | struct, `deny_unknown_fields` | `Struct` (decode with `onExcessProperty: "error"`) |
| variant | `{ "_tag": "camelCase", …record fields }`, `{ "_tag", "value" }` for other payloads, `{ "_tag" }` with none | internally tagged enum | `Union` of `TaggedStruct` |
| enum | camelCase string | unit enum | `Literals` |
| flags | object of booleans, all keys present | struct of bools | `Struct` of `Boolean` |
| option | value or `null` | `Option` | `NullOr` (`option<option<T>>` rejected) |
| result | `{ "_tag": "ok" \| "err", "value" }`, `null` for `_` | `WitResult` | `Union` of `TaggedStruct` |
| list, tuple | array | `Vec`, tuple | `Array`, `Tuple` |
| u8–u32, s8–s32 | number | native ints | `Int` + range |
| u64, s64 | **decimal string** | `U64`/`S64` newtypes | `BigIntFromString` + range |
| f64 | number | `f64` | `Finite` |
| f32 | number, shortest form | checked `F32` newtype | rounds with `Math.fround`, re-encodes shortest |
| char, string | string | `char`, `String` | single scalar / well-formed UTF-16 |
| type alias of a primitive | same as target | `type` alias | **branded** (`SessionId`) |

Bugs that only the property test found:
1. **serde_json's default float parser isn't exactly rounded.** f64s came back one ulp off. Rust needs `serde_json/float_roundtrip`.
2. **Rust silently accepts out-of-range f32** (`1e39` becomes infinity and is written as `null`). The generated `F32` newtype rejects it, and TS bounds f32 by the rounding limit (3.4028235677973366e38), not by f32's maximum.
3. **TS has to write f32 in shortest form** (`0.1`, not `0.10000000149011612`) to match Rust byte for byte.

Open for M3:
- The Rust types here are **generated mirrors**, not the types `wasmtime`/`wit-bindgen` generate for the extension boundary. M3 either generates serde impls for the bindgen types (same crate) or converts at the boundary.
- No JSON encoding yet for resources, streams, futures, `map`, fixed-length lists, `option<option<T>>`, or `error-context`. `list<u8>` is an array of numbers, so base64 is worth considering.
- Rust treats a missing `option` key as `null`, but Effect requires the key. That's harmless, but the two sides aren't symmetric.
- WIT keywords used as field names need `%` (`%flags`, `%stream`).

### P4 passed (2026-11-03)

`spike/p4-frames`. `./run.sh` opens a live terminal window; `./run.sh --scenario` runs the stress script, takes screenshots, and writes `out/metrics.json`. A Rust daemon (P1's session plus a WebSocket server, `tungstenite`) sends run-encoded frames to Electron 45, which draws them with Canvas 2D in Latte colors.

Measured at 137×37, on a real window:
| Phase | Frames | Active time | fps | Draw p95 | Frames over 25 ms |
|---|---|---|---|---|---|
| `seq 1 300000` | 15 | 224 ms | 63 | 0.6 ms | 0 |
| `cat` of 2.5 MB | 3 | 31 ms | 65 | 0.4 ms | 0 |
| vim, 240 PageDowns | 144 | 2.3 s | 62 | 0.4 ms | 0 |
| `top` | 4 | 2.0 s | (top's own 1 s refresh) | 0.4 ms | 0 |

The daemon captures and encodes a frame in 28 µs (p50) and 44 µs (p95). Screenshots confirm correct output for the prompt, `seq`, vim, and `top` (inverse header, aligned columns).

Findings for M3:
1. **Style runs fix P1's frame size.** A full 137×37 screen is about 5.5 KB instead of about 71 KB per-cell, roughly 13× smaller. Vim paging costs about 340 KB/s.
2. **Canvas 2D is enough.** Drawing takes 0.6 ms at worst against a 16.7 ms budget. The WebGL fallback isn't needed.
3. **Frame pacing needed three changes to reach 60 fps under floods:** deadline-based ticks instead of "16 ms since the last frame," a 1 ms socket poll instead of 2 ms, and 16 KB parse chunks instead of 64 KB, so the PTY reader releases the terminal lock more often. Before those, floods ran at about 24–49 fps.
4. **One capture took 7.9 ms,** from lock contention with the reader. M3 should snapshot the dirty rows under the lock and encode outside it.
5. `capturePage` stalls the window for 80–100 ms. That's a test artifact, so screenshot time is excluded from the metrics.
6. **Not covered yet:** wide-character and emoji alignment (per-character fallback, untested), font fallback and ligatures, selection, scrollback viewport, resize under load, and macOS Option-key composition.

### P5 passed (2026-11-03)

`spike/p5-folds`, run with `./run.sh`: one guest crate builds five components, and a wasmtime 50 host runs 12 checks. The folds reuse P3's generated event types. All 12 pass.

What it proves:
- **A fold is a component with zero imports, and the host enforces it.** It reads a component's import list before loading and refuses anything that isn't empty:
  - `rogue-spawn`, which imports `process`, is refused.
  - `rogue-wasi`, a fold that merely reads the clock, is refused. It picked up 15 WASI imports.
  - The reactor is refused as a fold.
- **The guarantee holds even without that check.** Folds are instantiated with an empty linker, so a component that imports anything can't instantiate ("function implementation is missing"). The rogue fold's side effect (`touch /tmp/mozaic-p5-pwned`) never happened.
- **Replay works.**
  - One fact folds into state.
  - A history of 8 events (including ones this fold ignores) replays to the expected block index.
  - **Snapshot + tail = full replay at all 9 split points.**
  - Two fresh instances produce byte-identical states.
- **A fold stuck in a loop can't hang replay.** It traps with `OutOfFuel`.
- **Reactors get capabilities through a separate linker.** The same events through the reactor spawned `echo` twice (blocks b2 and b3 failed) and emitted two `notification.raised` events.

Findings for M3:
1. **Build folds for `wasm32-unknown-unknown`, then wrap them with `wasm-tools component new`.** Rust's `wasm32-wasip2` target links WASI even when the fold doesn't use it, so a fold built that way fails the zero-imports rule. `unknown-unknown` with `std` plus `wit-bindgen` gives a 259 KB component with no imports.
2. **Fuel counts WebAssembly operations, not time.** About 38 M fuel per ms here, scaling linearly (50 M ≈ 2 ms, 5 B ≈ 131 ms). Real events cost 9 k–26 k fuel, so a 50 M budget per event leaves about 2,000× headroom. Pair fuel (deterministic) with epoch interruption (wall-clock) in M3.
3. **Fuel has to be set before instantiation,** because instantiating runs guest code too.
4. **The fold engine runs deterministically:** NaN canonicalization and deterministic relaxed SIMD are on, and there are no clocks or randomness because there are no imports.
5. **Passing state as JSON in and out of every event costs O(state) per event,** and the fuel grows with the index. M3 should keep state inside the fold instance and serialize only at snapshots.
6. wasmtime 50 has its own error type rather than `anyhow`, so conversion happens at the boundary.

### P6 passed (2026-11-03)

`spike/p6-zsh`, run with `cargo test --release -- --test-threads=1`. The integration is `shell/zsh/.zshenv` plus `mozaic-integration.zsh`, about 60 lines. Each test starts a launchd-like zsh (minimal environment, as `mozaicd` would) twice: plain, and with Mozaic's `ZDOTDIR`. It compares the two using the real config: oh-my-zsh, `af-magic`, 19 plugins including autosuggestions and syntax highlighting, and `.zprofile`.

How the integration works (Ghostty's approach):
- Mozaic's `.zshenv` hands `ZDOTDIR` back to the user right away and sources their `.zshenv`. zsh then reads the user's own `.zprofile`, `.zshrc`, and `.zlogin` as usual.
- A one-shot `precmd` installs Mozaic's hooks at the first prompt, after the user's config has run. The status capture goes first in `precmd_functions` and the marks go last, and the `PS1` marks are re-added whenever a theme rewrites the prompt.

What it proves, for both login (`-il`) and interactive (`-i`) shells:
- **The prompt renders identically,** including af-magic's two lines and the git branch.
- **Identical with and without Mozaic:** 373 aliases, functions (minus `__mz*`), `PATH`, `setopt`, 146 key bindings, theme and plugin count, `ZDOTDIR` (unset), `HISTFILE`, the user's own precmd/preexec hooks (6 and 3, same order), and the whole environment.
- **Blocks work on the real config:** `echo hi` → output and exit 0, `false` → 1, `exit 7` → 7, `cd /usr` → cwd `/usr`, `seq 1 60` → 60 lines. All 9 prompt marks sit on af-magic's first prompt line.
- **No startup cost.** It's about 1.2 s either way, since oh-my-zsh dominates.
- **A nested `zsh` inside a Mozaic shell loads the user's plain config.** That's correct, and it means nested shells have no marks.

**Incident.** The first run wrote 91 test commands to the real `~/.zsh_history` and one entry to `~/.z`. I had set `HISTFILE` in the environment, but **macOS's `/etc/zshrc` sets `HISTFILE=${ZDOTDIR:-$HOME}/.zsh_history` unconditionally.** Both files were backed up and only the test lines removed. The fix: test shells now run with a throwaway `HOME` of symlinks to the real dotfiles, minus history, `.z`, and completion dumps. A test now checks that the real files' modification times don't change.

Findings for M3:
1. **`HISTFILE` can't be steered through the environment on macOS.** `/etc/zshrc` derives it from `ZDOTDIR`/`HOME`. Any test or sandbox shell needs its own `HOME`.
2. **Mozaic leaves `PROMPT_EOL_MARK=''`** (P1's finding). That's the only user-visible setting the integration changes. It should become a setting.
3. **In zsh, `"${array:#pattern}"` inside double quotes filters the joined string, not the elements.** Use `${(@)array:#pattern}`. This tripped the first comparison run.
4. **Nested shells, `ssh`, and `sudo -s` don't carry the integration.** Fine for M3. ADR 0024 already covers labeling remote blocks.
5. **Not covered:** bash and fish (deferred by D66), Powerlevel10k's instant prompt, and starship.

### Assembly step 2: blocks in one stream (2026-11-03)

`spike/assembly`. `./run.sh` opens **your real zsh**: real `HOME`, real history, P6's integration, as a login shell with a launchd-like environment. `./run.sh --scenario` runs a scripted check with screenshots in a throwaway `HOME`.

What it does:
- **Every finished command becomes a block** in a Latte card: command, cwd · duration, and a status chip (`✓`, `exit n` in red, or `interrupted` in orange for ⌃C). Its output keeps its colors (`ls`, `git log`, SGR bold/underline/background). Clicking the header collapses the block.
- **The live area is a canvas at the bottom of the stream.** It runs from the latest prompt mark to the last row with content, so it shows the prompt (af-magic's two lines plus right prompt) and any running command. Full-screen apps (vim) take over the window and hand it back on exit.
- **Output reflows.** Rows the terminal soft-wrapped (alacritty's `WRAPLINE`) are joined into whole lines and re-wrapped to the window, and trailing padding is dropped. A real terminal can't do this.
- **The stream stays pinned to the bottom** using `flex-direction: column-reverse`, the native chat-style scroll anchor.
- Paste goes through bracketed paste when the shell asks for it.

Findings for M3:
1. **Capture a block's output in the PTY reader at the moment `133;D` arrives,** not on the daemon's next tick. In between, the line editor can redraw the rows.
2. **Type-ahead echoes into the terminal grid** (keystrokes typed while vim exits). Real terminals show the same artifact. Mozaic could strip the input echo region from blocks.
3. **Opaque canvases start black,** so the last fractional device pixel showed as a dark line. Fill the whole canvas on every resize.
4. **CSS `display` overrides the `hidden` attribute.** Add `[hidden] { display: none !important }`.
5. **Second history incident.** The first scripted run drove the real shell with the real `HOME` and added 6 commands to `~/.zsh_history`. They were backed up and removed. Scenario mode now always uses a throwaway `HOME`, checked by comparing modification times.
6. **Not yet:** reattaching after the window closes (closing ends the shell; step 3), selection and copy from the live canvas (block text is ordinary selectable DOM), block actions (copy, re-run, send), and blocks for commands that never print a prompt mark (nested shells, `ssh`).

### Assembly step 3: event log, fold, snapshot on attach (2026-11-03)

`spike/assembly`:
- `./run.sh` builds everything, starts the daemon if it isn't running, and opens a window. **Closing the window leaves the shell running.** `./run.sh --stop` stops the daemon.
- `./run.sh --scenario` runs the three-phase check below.

How it fits together:
- **Events are defined in WIT** (`wit/blocks.wit`: `session-started`, `cwd-changed`, `block-started`, `block-finished` with styled output lines). P3's generator turns them into Rust serde types for the daemon and the fold, and Effect Schemas that the window decodes with `onExcessProperty: "error"`.
- **Each event is appended to SQLite** (`events`: seq, time, kind, version, payload) **and folded** by a zero-import WASM component (P5's load check and fuel budget) into `stream-state`. A snapshot is written every 25 events.
- **The daemon outlives the window.** It accepts a window at any time and sends `snapshot` (fold state at seq N), then `event`s and frames. While no window is attached, the shell keeps running and events keep being recorded.
- **Starting the daemon replays the log:** the latest snapshot plus the events after it. It then starts a new shell and records `session-started`, which the window draws as a "Shell restarted · time" divider (D64).

Three-phase check (throwaway `HOME`, real history and `~/.z` unchanged):
| Phase | What happens | Window received |
|---|---|---|
| a | first window runs 3 commands, then closes | snapshot of 1 item (start divider) |
| b | a new window attaches to the same daemon | snapshot of 4 items: divider + 3 blocks, shell still live |
| c | `kill -9` the daemon, start it again, attach | **replayed 2 events after the snapshot at seq 8 in 0.15 ms**; 6 items: old blocks, restart divider, new shell |

Findings for M3:
1. **Replay is fast.** A few events after a snapshot took about 0.15 ms, and 10 events from zero about 0.19 ms. Fold cost won't matter until state is large (P5 finding 5).
2. **Session facts belong in events, not window guesses.** The window guessed `home` from the first `cwd` it saw, so replayed blocks showed full paths until `session-started` carried `home`.
3. **The window must handle `snapshot` and `event` through one code path,** which it does: snapshot items reuse the event renderers.
4. **The port check in `run.sh` (`nc -z`) logs a failed handshake.** It's harmless, but M3 needs a real health endpoint.
5. **Known issue:** after reattaching, the resize makes zsh redraw only part of af-magic's two-line prompt (the dashed line goes missing until the next prompt).
6. **Not yet:** running commands aren't restored after a daemon restart (no PTY holder in the spike; D63), there are no event versions or upcasters in use, and live frames aren't replayed (by design, D48).

### Assembly step 4: `@` talks to Claude in the stream (2026-11-03)

`spike/assembly`: `./run.sh` for real use, and `./run.sh --agent-scenario` for a scripted check (two real Claude turns on Haiku, from the user's Claude settings, in a throwaway shell `HOME`).

How it fits together:
- **`@ question` is caught by zsh, not the window.** The assembly's copy of the integration binds Enter to a widget. If the line starts with `@`, the widget saves it to history (`print -s`), emits `OSC 6973;agent;<text>`, and accepts an empty line. Your shell stays the input editor, and autosuggestions and syntax highlighting keep working.
- **One long-running WASM agent extension owns one Claude session.** It's P2's ACP client reshaped into a loop that pulls prompts from the host. It starts on the first `@` (`claude-agent-acp`, in the shell's cwd) and is multi-turn after that.
- **Updates flow back as live messages:** text chunks, tool calls, and tool terminal output and exit codes. **Each finished turn is one logged event** (`agent-turn-finished`, typed in WIT), folded and snapshotted like command blocks.
- **Permission requests block the extension's thread** until the window answers. The window shows buttons inside the agent block, and pending requests are re-sent when a window reattaches.
- **D51 is live.** After `cd /tmp`, the next turn was prefixed with `[Mozaic context: The user's shell is now in /tmp.]`, and the block shows "told Claude: …".

What the scripted check showed:
| Turn | Result |
|---|---|
| `@ what is 2+2?` | agent block, answer "4", 3.4–4.0 s |
| `cd /tmp`, then `@ use the bash tool to … touch mozaic-agent-probe.txt` | context note sent; **permission #1 asked** for `cd /tmp && touch …`; the window's button answered `allow-once`; the tool row shows its output and ✓; 6.8–8.6 s |
| daemon restart on the same log | 9 events replayed in 0.2 ms; both agent turns render from the snapshot exactly as they did live |

Findings for M3:
1. **Claude Code resets its Bash cwd to the session directory after every command** ("Shell cwd was reset to …"), so Claude `cd`s into `/tmp` inside each command. That confirms D51's context note is needed, not optional.
2. **Starting the agent on the first `@` adds about 2.5 s to that turn** (P2 finding 6). M3 should start the session in the background when a stream opens.
3. **Turns in progress don't survive a reattach.** Only finished turns (from the log) and pending permissions do. M3 should log `agent-turn-started` plus periodic progress, or keep the live turn in the daemon's state.
4. **Claude Code writes session transcripts to the real `~/.claude/projects`,** because the adapter needs the real `HOME` to log in. The test turns left 4 sessions in two folders named after the test directories.
5. **Prose renders in the UI font** (paragraphs, fenced code, inline code), as D25 asks. Full Markdown is open.
6. **Not yet:** cancelling a turn, model and mode pickers (ACP `configOptions`), `/` skills (ACP `available_commands_update`), and `fs/*` edits shown as diffs.

### Assembly step 5: one markdown panel (2026-11-03)

`spike/assembly`: `mz open <file.md>` in the shell (the cmux `markdown` replacement, D32). `./run.sh --doc-scenario` runs the scripted check.

How it fits together:
- **`mz open` is a shell function** in the assembly's integration. It resolves the path and emits `OSC 6973;open;<path>`. The daemon records `doc-opened`, and the panel's close button records `doc-closed`. The fold keeps `doc` in `stream-state`, so the open document is part of every snapshot.
- **The daemon watches the open file** by checking its modification time and size each tick, and pushes `doc` messages with the content (up to 2 MB). It resends on every reattach.
- **The window renders with `marked`** in a panel beside the stream, in Latte styles (headings, tables, code, quotes). On reload it keeps the scroll position and flashes briefly. Links open in the default browser instead of navigating the app. The terminal re-fits when the panel opens or closes (132 → 70 columns here).

What the scripted check showed:
| Step | Result |
|---|---|
| `printf … > ~/scenario-doc.md`, then `mz open` | panel shows "Scenario doc" |
| append a heading, table, and list from the shell | **reloaded live**: the panel contains "Added live" and renders the table |
| `mz open ~/source/mozaic/docs/spike-m2.md` | panel switches to the real doc (wide tables, inline code, checkmarks) |
| close the window, reattach | panel restored with `spike-m2.md` |
| click ✕ | panel hidden; `doc-closed` logged |

Findings for M3:
1. **Change detection by modification time and size, polled every 16 ms, is enough for one file.** Several panels need FSEvents (the `watch` capability, D67).
2. **`marked` output goes into `innerHTML`.** The CSP (`script-src 'self'`) blocks inline scripts and handlers. M3 should also sanitize, and decide on relative images (blocked now) and file links. *Done in M3 slice 2: DOMPurify sanitizes, nodes are inserted directly, web links open in the browser, and any other navigation is refused.*
3. **The panel is one fixed split.** Panels as canvas pieces (ADR 0004) and the panel pool (ADR 0011) are M3/M4.
4. **`${path:A}` resolves symlinks,** so a document opened through a symlinked directory shows its real path.

### Feel-test rule for scripted checks (2026-11-03)
- **Scripted checks never answer an agent's permission request.** The agent check announces that it needs your approval, and Mozaic notifies you. Checks that aren't testing permissions should use prompts that don't need any.

### Step 6: feel test, in progress (2026-11-03)

Feedback so far, each fixed in the spike and logged in its ADR:
- Agent turns: rendered in order with full Markdown and syntax highlighting (including WIT); tool calls collapse to the latest one; Explain mode for tool calls; asks inline in their tool row with a "needs approval" chip and an approval bar that never hides (ADR 0009)
- Approvals: never answered by scripts; a waiting approval notifies you and bounces the Dock (ADR 0007)
- `clear` starts a new stream session and a new Claude session (ADR 0012)
- Auto-collapse all but the latest N blocks, default 3 (ADR 0012)
- `command | @ question` asks about a command's captured output (ADR 0009)
- Frappé dark mode by default (ADR 0008)
- A restarted shell starts in its last directory (ADR 0023); in-progress turns survive a window reload (ADR 0020)
- Personal shell preferences stay in the user's config; Mozaic exports `TERM_PROGRAM=Mozaic` (ADR 0024)

Decided: **D74** (ADR 0020). Agent features render generically from ACP, and which ones get built is evaluated one by one (backlog).

### M2 verdict (2026-11-03)

> "everything feels okay for the most part. I can't replace it with cmux yet until I actually like... use it, yknow?"

- **The stack is proven.** Every probe passed, and assembly steps 1–5 work end to end on the real shell and the real Claude.
- **The feel is acceptable, not yet "better than cmux."** That question can only be answered by daily use, which needs the M3 MVP (workspaces, palette, notifications, and the rest of the one stream).
- **M2 is closed. "Replace cmux for core work" moves to M3's pass condition,** where it already lives.

### P7 fold scale (M3 slice 0, 2026-11-04)

`spike/p7-fold-scale`, run with `./run.sh`. The question was what folds cost as extensions grow toward 100 or more, before choosing the fold world (ADR 0019). One WIT world exports every shape under test, so all options run the same code. There are three guests, each built for `wasm32-unknown-unknown` and wrapped as a zero-import component on wasmtime 50:
- **tiny:** counts events, with no serde. The floor for a small extension.
- **blocks-small:** P5's blocks fold, size-optimized, with a 64 KB stack.
- **blocks:** the same fold as P5 built it, with a 1 MB stack.

Each measurement runs in a fresh process and reads peak RSS.

| | tiny | blocks-small | blocks |
|---|---|---|---|
| Component | 24 KB | 102 KB | 194 KB |
| Compiled code | 138 KB | 343 KB | 537 KB |
| Compile time | 4.0 ms | 7.4 ms | 11.4 ms |
| Memory per extension, compiled (100 of them) | 0.45 MB | 0.92 MB | 1.22 MB |
| Memory per extension, with one live instance | 0.53 MB | 0.99 MB | 1.33 MB |
| Precompiled `.cwasm`, load time (`deserialize_file`) | 60–84 µs | 100–108 µs | 107–134 µs |
| Precompiled, memory per extension, loaded (100 of them) | 0.13 MB | 0.31 MB | 0.39 MB |
| Precompiled, memory per extension, with one live instance | 0.20 MB | 0.38 MB | 0.48 MB |
| Instantiate | 12 µs | 12 µs | 16 µs |
| Memory per instance (1,000 instances, 10 events each) | 73 KB | 75 KB | 108 KB |
| Memory per stream inside one instance (1,000 streams) | 0.1 KB | 0.5 KB | 0.5 KB |

blocks-small as state grows. Each catch-up is 500 events, which adds 250 blocks:

| Blocks before | Snapshot after | Per event, state kept in the instance | Per event, state passed in and out | 500 events in one batch, warm instance | The same batch, fresh instance | Instantiate + restore |
|---|---|---|---|---|---|---|
| 100 | 21 KB | 0.6 µs | 39 µs | 0.23 ms | 0.25 ms | 0.10 ms |
| 1,000 | 76 KB | 0.6 µs | 404 µs | 0.57 ms | 0.61 ms | 0.31 ms |
| 10,000 | 630 KB | 0.7 µs | 3.8 ms | 3.87 ms | 3.88 ms | 2.07 ms |

Findings:
1. **Compiled code is the biggest fixed cost per extension,** whatever the fold model: 0.45–1.2 MB of memory and 4–11 ms to compile. That's about 45–120 MB and 0.4–1.1 s for 100 extensions, before any fold runs.
2. **An instance per stream costs 73–108 KB.** At 20 extensions × 100 streams that's 150–220 MB. A shared instance costs 0.1–0.5 KB per stream.
3. **Passing state in and out of every event grows with the state:** 3.8 ms per event at 10,000 blocks, against 0.7 µs when it stays in the instance.
4. **Folding a batch is cheap, and a fresh instance adds almost nothing:** 500 events cost 0.25–3.9 ms including instantiation. So running a fold only when its state is read is viable.
5. A smaller stack (64 KB rather than 1 MB) and size optimization cut instance memory by about a third.
6. **Precompiling cuts the fixed cost about threefold** (added 2026-11-05). Loading a `.cwasm` from disk with `deserialize_file` maps it rather than compiling: 0.06–0.13 ms per extension instead of 4–11 ms, and 0.20–0.48 MB with one live instance instead of 0.53–1.33 MB. That's about 20–50 MB and 6–13 ms for 100 extensions. Each `.cwasm` is tied to the wasmtime version and engine settings, so it's rebuilt when either changes.

### P8 fold reads (M3 slice 0, 2026-11-05)

`spike/p8-fold-reads`, run with `./run.sh`. The question was how anything other than an attaching window reads a fold's state, before choosing (ADR 0019). Three WIT worlds share the P7 per-stream exports (`snapshot`, `restore`, `close`) and differ only in how state is read:
- **whole:** the reader calls `snapshot` and decodes the whole state.
- **queries:** a generic `query(stream, name, args)` export answers in JSON. The blocks fold answers `session-busy` and `last-blocks`.
- **view:** `apply` returns a small view (`running`, `blocks`) after each event, and the host caches it.

Each world is built from P7's tiny and blocks-small guests (size-optimized, 64 KB stack) for `wasm32-unknown-unknown` and wrapped as a zero-import component on wasmtime 50. Each timing has one warm-up call first, and two runs agreed within about 10%.

Code each read model adds per extension:

| | tiny | blocks |
|---|---|---|
| whole: component / compiled code | 22.6 KB / 121 KB | 100.5 KB / 327 KB |
| queries | +3.0 KB / +18 KB | +5.9 KB / +33 KB |
| view | +3.4 KB / +17 KB | +1.7 KB / +16 KB |

Compile times ran 8–21 ms here, and the differences between worlds were within noise.

blocks-small, reading one stream. Each read decodes its answer on the host:

| Blocks | Snapshot | whole: snapshot only | whole: snapshot + decode | queries: `session-busy` | queries: last 10 blocks | view: cached | apply per event, whole or queries | apply per event, view |
|---|---|---|---|---|---|---|---|---|
| 100 | 6 KB | 29 µs | 48 µs | 0.9 µs | 6.0 µs | 0.07 µs | 1.2 µs | 1.6 µs |
| 1,000 | 61 KB | 240 µs | 360–390 µs | 0.8 µs | 4.5–5.1 µs | 0.06 µs | 0.9–1.1 µs | 1.3–1.4 µs |
| 10,000 | 614 KB | 2.3 ms | 3.2–3.5 ms | 0.6 µs | 4.0 µs | 0.05 µs | 0.8 µs | 1.1 µs |

Findings:
1. **Reading the whole state grows with the state:** 48 µs at 100 blocks and 3.2–3.5 ms at 10,000. The guest's encode is about two thirds of it.
2. **A query costs the size of its answer,** whatever the state's size: under 1 µs for a yes or no, and 4–6 µs for 10 blocks. At 10,000 blocks that's about 5,000 times cheaper than reading the whole state.
3. **A cached view is the cheapest read (0.05–0.07 µs),** but every event pays to build it: +0.3–0.4 µs, about 35% more per apply, whether anyone reads it or not.
4. **Queries cost nothing on apply.** The queries world applies at the same speed as the whole world.
5. **Each read model adds 16–33 KB of compiled code per extension.** That's 2–3 MB across 100 extensions, small next to the 120–330 KB base.
6. **A trap poisons the whole instance** (`host trap`). After one stream's `apply` runs out of fuel, every later call fails with `cannot enter component instance`, including `apply` and `snapshot` for other streams. Their state since their last snapshot is gone with the instance, so the host rebuilds them on a fresh one from the snapshot and the events after it.
7. **Fuel and epoch interruption each cost about 20%; both together cost about 35%** (`P8_LIMITS=none|fuel|epoch|both ./host reads ...`, three runs each). The numbers above ran with fuel.

   | | none | fuel | epoch | both |
   |---|---|---|---|---|
   | apply per event | 0.65 µs | 0.80–0.82 µs | 0.74–0.77 µs | 0.82–0.88 µs |
   | `session-busy` | 0.53–0.57 µs | 0.60–0.69 µs | 0.57–0.60 µs | 0.61–0.65 µs |
   | whole snapshot, 10,000 blocks | 1.57–1.63 ms | 1.88–1.92 ms | 1.93–1.96 ms | 2.21–2.24 ms |
8. **About 10 million fuel is 1 ms of heavy work on an M5 Pro** (`host fuel`). Fuel is roughly one unit per WebAssembly instruction. An apply of `block-started` uses about 5,500, `session-busy` about 2,100, the last 10 blocks about 24,000, and a whole 10,000-block snapshot about 21 million (1.9 ms).
9. **A fold's memory never shrinks** (`host memory`, the blocks fold's linear memory as tracked by a `ResourceLimiter`):

   | | Linear memory |
   |---|---|
   | Fresh instance | 0.12 MB |
   | One stream, 1,000 / 10,000 / 100,000 blocks | 0.25 / 1.44 / 9.5 MB |
   | After a snapshot of the 10,000 / 100,000 (614 KB / 6.1 MB encoded) | 3.4 / 25.3 MB |
   | After closing the 100,000-block stream | 25.3 MB |
   | Then a new 10,000-block stream | 25.3 MB |
   | A fresh instance with 100 streams of 1,000 blocks | 7.9 MB |

   - State costs about 100–150 bytes per block.
   - A snapshot needs room for the encoded copy as well, so memory peaks at about 2.5 times the state.
   - Closing a stream frees its memory inside the fold, and later streams reuse it, but the instance keeps its peak until it's dropped.
