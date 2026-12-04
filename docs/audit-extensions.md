# Extension audit

Read from the code on 2026-11-13 for [Release 1](release-1.md). Line numbers are as of that day. Each finding names where it lives and what Release 1 does about it. Paths are relative to the repo root.

## 1. What's baked into the app and daemon

Opinionated features that live outside any extension, ordered from most opinion baked in to least. "Owner" is the extension that should hold it (D138). "Needs" is what has to exist before it can move. Sizes are S, M, or L.

### Low layers

| # | What | Where | Owner | Needs | Size |
|---|---|---|---|---|---|
| 1 | `@` and `cmd \| @ question`: zsh catches the line, OSC 6973 signals agent-wanted, agent, or agent-next, and the daemon sends `mozaic:agent/prompt` with a 10 KB + 40 KB excerpt | `shell/zsh/mozaic-integration.zsh`, `crates/mozaic-vt/src/osc.rs:72-83`, `crates/mozaic-terminal/src/capture.rs`, `crates/mozaic-terminal/src/excerpt.rs`, `crates/mozaicd/src/terminals.rs:435-451,509-544` | agent | `[[input-mode]]`; OSC 6973 becomes a generic shell-signal fact the agent hears. **Done, 2026-11-19 (D199)** | M |
| 2 | Docker terminals (D147): devcontainer parsing, container names, the launch script, the This Mac / Docker chip, `rebuild` in the window protocol | `crates/mozaicd/src/containers.rs`, `terminal.rs:322-360`, `terminals.rs:126-150`, `shell/docker/enter.sh`, `app/src/renderer/ContainerChip.tsx`, `containers.ts`, `wit/window.wit` | new `mozaic:containers` (no extension owns the job) | A launch hook: opening a terminal asks for program, args, and env before the shell starts; `[[chip]]`. **Done, 2026-11-19 (D200),** with the chip as an `[[item]]` | M–L |
| 3 | The agent UI: turns, tool rows, diffs, session bar, context meter, the Claude field, prompt recall, selection bar, Ask sidebar, excerpt paste, right-click Agent menu, the Claude app and logo | `app/src/renderer/Turns.tsx`, `turns.ts`, `Diff.tsx`, `diff.ts`, `SessionBar.tsx`, `meter.ts`, `AgentInput.tsx`, `AskPanel.tsx`, `excerpts.ts`, `claude.ts`, `streamed.ts`, `resume.ts`, `options.ts`, `prompts.ts` (about 1,800 lines); `Sidebar.tsx:45-80`, `textMenu.ts:27-38`, `icons.tsx` | agent (name and logo from the provider) | `frontend.js`, a session-view slot in the terminal stream, menu items | L |
| 4 | The terminal stream: blocks, Re-run, the ⋮ menu, chapters (D150), Detailed / Compact / Raw, `?` search, the command input for HTTP-style scratches, the status strip | `Blocks.tsx`, `chapters.ts`, `DensityButton.tsx`, `BlockMenu.tsx`, `SearchInput.tsx`, `CommandInput.tsx`, `Composer.tsx`, `StreamView.tsx`, `output.ts` (about 1,000 lines); `keys.ts:46-50` | terminal | `[[panel]]`, `[[block-action]]`, input modes. Chapters mix in agent turns, so they stay window code | L |
| 5 | Canvas, tiling, list view, groups, the Include picker, the tab strip, per-kind New terminal / Open file | `Canvas.tsx`, `canvas.ts`, `grid.ts`, `GroupFrame.tsx`, `ListView.tsx`, `tabs.ts`, `WorkspaceView.tsx`, `IncludePicker.tsx`, `PanelMenu.tsx`, `pool.ts` (about 2,300 lines); `Canvas.tsx:440-480` | canvas | A layout-provider point and a panel-type API layouts call | L |

### Daemon and CLI

| # | What | Where | Owner | Needs | Size |
|---|---|---|---|---|---|
| 6 | Long-command announcing | `crates/mozaicd/src/terminals.rs:292-345` | attention, with terminal logging `run-finished` | A terminal reactor | S |
| 7 | Port chips: scanning a terminal's processes every second, `port-opened` / `port-closed`, Stop | `crates/mozaicd/src/ports.rs`, `terminals.rs:189-251`, `server.rs:444-462`, `app/src/renderer/Ports.tsx` | terminal | A terminal reactor; host imports for a terminal's process ids, its listening sockets, and signaling a process; `[[chip]]`. **Done, 2026-11-18 (D197),** as `mozaic:pty` facts and terminal's `port-chips` items | M |
| 8 | MCP tools `list_panels`, `recent_commands`, `command_output`, `open_file`, and the Claude-flavored instructions | `crates/mozaicd/src/bin/mozaic/mcp.rs:13,120-175,247-430` | workspace, terminal, file; agent owns the instructions | `open_file` and `recent_commands` can be `[[tool]]` today; `command_output` needs the terminal reactor; `list_panels` needs panel kinds to describe themselves. **Done, 2026-11-18 (D198)** | M |
| 9 | `mozaic http`, the HTTP / JSON scratch's curl and colored JSON | `crates/mozaicd/src/bin/mozaic/http.rs`; the kind is in `extensions/terminal/mozaic.toml` | scratch | `[[command]]` putting a shim on the shell's PATH. **Done, 2026-11-19 (D201),** as `mozaic <name>` | M |
| 10 | Layout templates: the TOML format, list, read, save, and the open steps | `crates/mozaicd/src/templates.rs`, `server.rs:381-434`, `wit/window.wit:74-133`, `app/src/renderer/templates.ts`, `WorkspaceMenus.tsx`, `panels.ts:262-290` | workspace (canvas for positions) | Saving and recreating each panel kind through `[[panel]]` | M |
| 11 | `list-folder` for the Files tree | `crates/mozaicd/src/folders.rs`, `server.rs:521-530`, `app/src/renderer/FilesApp.tsx`, `files.ts` | file | A `mozaic:file/list-folder` request now; the tree needs `frontend.js` | S |
| 12 | Small hard-codes: one `[retention] block-output` for every kind; `[terminal] keep-prompt-eol-mark` in core settings; the daemon allows only the `agent` and `note` scratch modes; `clear` intercepted as a session reset | `crates/mozaicd/src/server.rs:134-138,267-282`, `settings.rs:14-31`, `extensions.rs:26-29,88-100`, `__mz_accept_line` in the zsh integration | terminal, file, scratch | Retention and scratch modes declared by their owners in `mozaic.toml` | S |

### Window

| # | What | Where | Owner | Needs | Size |
|---|---|---|---|---|---|
| 13 | Inbox, Updates, and when to notify (`notifies()` names agent approvals; the Dock bounce) | `Inbox.tsx:177-188`, `signals.ts:12` | attention | Attention decides in its reactor; a window-focus fact; a notify message to Electron | M |
| 14 | The command palette's scratches and the scratch host, ⌘P, Note formatting, command quoting, the warm spare | `Scratch.tsx` (`:81-95`, `:153`, `:162`), `scratch.ts`, `atoms.ts:353` | scratch (Note formatting to file) | `frontend.js`, a keybinding point | M |
| 15 | The file panel: Read / Edit, CodeMirror, images | `FilePanel.tsx`, `editor.ts`, `images.ts`; `panelTypes.tsx:64-73` | file | `[[panel]]`, `[[viewer]]`. `markdown.ts` and `languages.ts` stay as shared UI | M |
| 16 | The Workspaces app | `WorkspacesTab.tsx`, `WorkspaceMenus.tsx` | workspace | `frontend.js` | M |
| 17 | Themes: Frappé and Latte, ANSI palettes, the theme enum, the window background | `styles.css:1-70`, `palette.ts`, `theme.ts`, `wit/canvas.wit:120-124`, `app/src/main/main.ts:19` | canvas | `[[theme]]` as data | S |
| 18 | What's new (33 entries) | `features.ts`, `WhatsNew.tsx`, seen state in `localStorage` | catalog, with entries from each extension | `[[feature]]`, carried by the catalog | S |
| 19 | Suggested groups | `suggest.ts`, `GroupFrame.tsx`, dismissed list in `localStorage` | workspace (`suggest-groups` moves from canvas) | A reactor writes a suggestion fact | S |
| 20 | Explain mode | `Sidebar.tsx:165-172`, `Turns.tsx:230-251`, `toolModeAtom` | agent | `[[rail-action]]`, a per-window extension store | S |
| 21 | The palette's Repeat and Prompts | `CommandPalette.tsx:85-105`, `recentAtom` in `atoms.ts` | terminal (Repeat), agent (Prompts) | `[[command]]` | S |
| 22 | Settings special cases: `RailEditor`, `SessionOptions` | `SettingsScreen.tsx:36,122-125,241,331-338`, `RailEditor.tsx` | canvas, agent | A setting-editor point, or "choices come from this query" on a setting | S |

### Across all of it

- `frontend.js` (D56, D157) and manifest contributions (D155) gate every window item.
- `app/src/renderer/styles.css` (3,691 lines) mixes every feature, so each move also takes its CSS with it.
- Three window behaviors keep state in `localStorage` (Explain mode, seen features, dismissed groups). They need a per-window extension store.
- The renderer names 61 `mozaic:<pkg>/<name>` strings: workspace 16, file 12, canvas 9, agent 9, scratch 6, terminal 4, git 3, attention 2. Release 1 ends with none outside the generic hosts.
- The sidebar apps: Workspaces, What's new, Files, Claude, Updates, Inbox, Scratch, and Explain are hard-coded (`Sidebar.tsx:87-182`, `apps.ts:38-44`). Only the Extension builder comes from an extension.

### What stays core

- **The log, fold host, and reactor host** (`crates/mozaic-log`, `mozaic-fold`, `mozaic-reactor`, `mozaic-host`): the source of truth and the capability boundary.
- **The shell holder and terminal emulation** (`crates/mozaic-pty`, `mozaic-vt` minus OSC 6973's agent cases, block boundaries in `capture.rs`, `crates/mozaicd/src/terminal.rs`, `input.rs`): latency-critical, and they keep shells alive across restarts. Their facts become `mozaic:pty` (D158), so core stops depending on the terminal extension.
- **The content store** (`crates/mozaic-content`).
- **The window protocol and transport** (core messages in `wit/window.wit`, `server.rs`, `watches.rs`, `app/src/main/relay.ts`, `daemon.ts`, `preload.ts`), minus `list-templates`, `read-template`, `save-template`, `list-folder`, `stop-process`, and `rebuild`.
- **Settings plumbing:** layering and comment-keeping saves (`settings.rs`), and the generic `SettingsScreen.tsx` and `settingRows.ts`.
- **Extension loading:** `extensions.rs`, `crates/mozaic-witgen`, `mozaic-wit-json`, and the login-shell environment (`environment.rs`).
- **The window shell:** `connection.ts`; the live grid (`Live.tsx`, `painter.ts`, `frame.ts`, `keys.ts`, `mouse.ts`, `pointer.ts`, `selection.ts`, `screen.ts`); the generic panel registry; the palette host; shared UI (Dropdown, DialogFrame, markdown, languages) as `@mozaic/ui`; Cut, Copy, and Paste.
- **Electron main** (`app/src/main/main.ts`): the window, relay, daemon start, native dialogs, notifications, and clipboard. Its one opinion, the background color, comes from the theme.
- **Catalog facts:** only the host knows what's loaded. They move under a core package name.

## 2. Duplication across extensions

| Finding | Where | Fix |
|---|---|---|
| `mozaic:ui` types copied, because witgen can't reply with another package's types | `wit/devtools.wit:3-29` copies `wit/ui.wit:3-31` (reason in ADR 0004 line 268); attention's own `severity` and an action with `strm` (`wit/attention.wit:4-16`) | witgen learns foreign reply types; devtools and attention use `mozaic:ui`. **Done for devtools, 2026-11-13;** attention's own `severity` and action remain |
| `content-ref` declared 4 times, converted by hand | `wit/reactor.wit:9`, `terminal.wit:4`, `file.wit:9`, `agent.wit:4`; `extensions/agent/src/session.rs:117-137`, `extensions/file/src/reactor.rs:51-61,162-165` | One shared type and `mozaic_reactor::content::{put, read}`. **Done, 2026-11-16:** `mozaic:common`'s `content-ref` |
| Run a process and collect its output, 4 times, with three kinds of shell quoting | `extensions/claude/src/reactor.rs:123,136-157`, `agent/src/session.rs:316-340`, `git/src/reactor.rs:25-47,148-156`, `devtools/src/reactor.rs:25-38,73-96,124-130` | `Process::run(..).await -> Output { code, lines, tail(n) }`, args always through `"$@"`. **Done, 2026-11-16:** `Process::run` and `Command::new` in `mozaic-reactor`, used by git, claude, agent, and devtools; git and devtools drop `futures`. Shell quoting is still done three ways |
| The npm adapter install, twice | `extensions/agent/src/container.rs:5-20`, `claude/src/reactor.rs:206-236` | One installer, moving to containers with the provider's adapter description |
| Request, check, emit, reply by hand in about 25 handlers and 45 `Reply::Err { value }` sites | `canvas/src/reactor.rs:27-208`, `scratch:55-176`, `attention:21-68`, `file:193-257`; workspace's `answer()` (`workspace/src/reactor.rs:99-114`) used by half its own handlers | Generated `From<Result<T, String>>` for each reply; `mozaic_reactor::record(&event, fact)`. **Started, 2026-11-16:** `WitResult` converts from `Result`, and `mozaic_reactor::record(stream, caused_by, fact, ok)` logs the fact and answers; workspace uses it in place of its own helper, and the rest move to it when they're next touched |
| An empty `impl Restarted` in 8 of 9 reactors | `git/src/reactor.rs:19-23` and others | A default method. **Done, 2026-11-16:** `impl Restarted for X {}` |
| The fold test envelope rewritten 9 times | `agent/src/folds.rs:412-470`, `terminal/src/lib.rs:226-270`, `workspace/src/folds.rs:242-290`, `attention/src/folds.rs:903-918`, and five more | `mozaic_fold::testing::Folded<F>`. **Started, 2026-11-16:** `mozaic_fold::folded!(State, module)` builds one, with `fold`, `fold_at` (upcasting an older version), `try_fold`, `ask`, and `on(stream)`; attention, canvas, catalog, devtools, and file use it, and agent, scratch, terminal, and workspace move to it when they're next touched |
| "A long run finished" announced in two places, with two `announce-after` settings and two duration formats (only the daemon's handles hours) | `agent/src/turn.rs:34-59`, `session.rs:817-826`, `crates/mozaicd/src/terminals.rs:292-345`; `wit/agent.wit:412`, `terminal.wit:189` | Attention owns `run-finished`; terminal and agent log it. **Done, 2026-11-18 (D196):** attention's `run-finished` request words every one, with one duration format; the two `announce-after` settings stay by choice |
| Facts that repeat a record's fields, copied field by field | `provider-ready` vs `provider` (`wit/agent.wit:78-87,185-194`), copied in `agent/src/reactor.rs:229-238` and `folds.rs:38-52`; also `signal-raised`, `port-opened`, `panel-placed` | Embed the record, as `panels-placed`, `tool-called`, and `repo-seen` already do |
| Typed consumer crates exist for only five packages; attention generates its own bindings despite `crates/mozaic-attention` | `crates/mozaic-{agent,attention,catalog,terminal,window}`, `extensions/attention/build.rs` | Generate a consumer crate for every package |

## 3. Extensions doing more than one job

| Extension | Job inside it | Where | Fix |
|---|---|---|---|
| agent | ACP sessions and turns | `session.rs:163-1106`, `reactor.rs:149-404` | Stays |
| agent | The provider slot | `reactor.rs:140-147,185-270`, `folds.rs:38-52` | Stays, with a fuller contract (§5) |
| agent | Installing the adapter into a Docker volume and starting it there | `container.rs:1-93`, `session.rs:49-53,275-340` | Moves to containers. **Done, 2026-11-19 (D200):** containers' `adapter-command` |
| agent | Raising attention signals | `turn.rs:28-84`, `session.rs:54,817-826,1060-1079` | `run-finished` and approvals go through attention's point |
| agent | Claude-only code: `_meta.claudeCode`, "Claude finished" and "needs your approval" titles, the sign-in message, the Ask Claude scratch | `turn.rs:11-18,45,75`, `session.rs:989`, `container.rs:31-38`, `mozaic.toml:31-36` | Moves to the claude provider |
| agent | Working out the adapter package by parsing `node_modules/` from the provider's args | `container.rs:44-59` | The provider states its adapter |
| canvas | Placement, camera, tabs, tiling, list view | `wit/canvas.wit:50-86,96-99` | Stays |
| canvas | The theme | `wit/canvas.wit:120-124,137` | `[[theme]]` data; canvas keeps the setting that picks one |
| canvas | Rails, hidden apps, sidebar order | `wit/canvas.wit:88-90,150-157` | Stays as settings (D161), owned by the sidebar's host |
| canvas | `suggest-groups` | `wit/canvas.wit:141` | Moves to workspace |
| terminal | Only a fold; the shell, ports, announcing, and containers live in the daemon | `extensions/terminal/src/lib.rs:1-209`; `crates/mozaicd/src/terminals.rs`, `containers.rs` | A terminal reactor over `mozaic:pty` (D158) |
| terminal | Settings for three jobs: how the stream looks, announcing, and Docker | `wit/terminal.wit:129-167,171-181,189-192,205-206,212` | Docker keys go to containers, announcing keys to attention. **Docker done, 2026-11-19 (D200)** |
| workspace | Fixed color and glyph palettes | `workspace/src/reactor.rs:16-22,86-97` | Names come from the theme |
| file | The `notes` setting | `wit/file.wit:103-104` | Goes with the Note scratch kind |
| claude | Probing, version matching, npm install, fallback | `claude/src/reactor.rs:118-298`, `matching.rs` | Stays as a provider; installs through the generic adapter description |

## 4. Hard-wired coupling

**Declared with `use`; the extension won't load without the other:**

| Edge | Where | Should be |
|---|---|---|
| scratch → terminal, agent | `wit/scratch.wit:56-59` | Optional |
| devtools → catalog | `wit/devtools.wit:64-66` | Optional. **Gone, 2026-11-16:** the catalog draws the installed list itself |
| agent → terminal | `wit/agent.wit:423-427` | Optional |
| git → terminal | `wit/git.wit:40-42` | Hard (git follows a terminal's folder) |
| claude → agent | `extensions/claude/wit/claude.wit:33-39` | Hard (a provider for the agent) |

**Not declared anywhere:**

- agent → attention requests (`agent/src/session.rs:54,824,1063,1078`)
- agent parsing the terminal's `docker:` shell prefix (`agent/src/container.rs:1,40-42`, mirroring `crates/mozaicd/src/containers.rs:82`) and querying the terminal (`session.rs:279`)
- git → the terminal's `current-session` query (`git/src/reactor.rs:49-54`)
- workspace → `"mozaic:terminal"` as the default kind (`workspace/src/reactor.rs:15,466-470`, `folds.rs:203-207`; `link { panel, terminal }` in `wit/workspace.wit:16-19`)
- the daemon's scratch modes → terminal and file (`crates/mozaicd/src/extensions.rs:26-29,88-99`)
- the daemon's terminal code → attention (`crates/mozaicd/src/terminals.rs:6,29,292-324`)
- attention's `approvals` setting (`wit/attention.wit:67-70`), which works only because the window checks for the agent (`app/src/renderer/signals.ts:12`)

**Fix:**

- Outgoing requests and queries are declared in WIT, as `reacts` and `logs` are, with an `optional` flag. Caret version ranges replace exact pins. **Done, 2026-11-19 (D202):** `world uses` and `world optional`, with caret matching on load.
- **Done, 2026-11-16:** every package's generated code has `PACKAGE`, which the extensions use instead of retyped names, except workspace's `"mozaic:terminal"`, which goes with its coupling. Generated stream-name constants replace retyped strings (`"mozaic:agent"` in `claude/src/reactor.rs:13` and `agent/src/reactor.rs:21`; `"mozaic:attention"` three times).

## 5. Missing extension points

| Job | Today | The point |
|---|---|---|
| Agent providers | One slot, and the last `provider-ready` wins; no choice, name, adapter description, or session meta | `provider-ready { name, adapter: option<{package, version, entry}>, session-meta }`, an agent `provider` setting, and a `provider-status` fact shown in a section (claude's `current-status` at `claude.wit:27-31` is read only by a test) |
| Terminal chips | Git, container, and port chips are app code; terminal's WIT offers nothing | `[[chip]]` naming a per-terminal query that returns a `mozaic:ui` row. **Done, 2026-11-18:** `[[item]]` in terminal's places is that, now with list answers and `shown-while` (D197); git's and port chips use it, the container chip waits for containers |
| Block actions | None (`docs/backlog.md:50-56`) | `[[block-action]] { id, label, request, visibility }` |
| Scratch modes | The daemon hard-codes `agent` and `note` (`crates/mozaicd/src/extensions.rs:88-99`) | The extension that owns the panel declares its modes |
| Themes | A closed enum (`wit/canvas.wit:120-124`) | `[[theme]]` |
| Panel kinds | Open strings (D119), but nothing declares one; workspace's `starts-with` is a closed enum (`wit/workspace.wit:138-141`); templates hard-code terminal and file fields (`crates/mozaicd/src/templates.rs:350-358`) | `[[panel]]` |
| Announcing | Done twice (§2) | Attention's `run-finished` fact, logged by others. **Done, 2026-11-18,** as a request (D196) |
| Sections showing another extension's state | Folds can't query, so devtools copies the catalog into its own log (`wit/devtools.wit:31-43`, `devtools/src/reactor.rs:48-71,143`) | Sections answered by a reactor, or the catalog shows its own. **Done for the installed list, 2026-11-16:** the catalog shows its own |
| Agent tools | Only git uses `[[tool]]`; four tools are hand-written in `crates/mozaicd/src/bin/mozaic/mcp.rs:128-160,260-275` | `[[tool]]` in workspace, terminal, and file. **Done, 2026-11-18 (D198):** the four are workspace's, terminal's, and file's `[[tool]]`s |

**What each extension publishes (D167).** These are the starting gaps from each package's WIT:

| Extension | Today | Add |
|---|---|---|
| terminal | 7 facts, 5 queries, no requests | Requests: open, run, send input, restart, stop a process. Fact: `input-mode-changed`. Point: input modes |
| git | 1 fact, 2 requests, 1 query | Facts: `branch-changed`, `status-changed`, `commit-made`. Request: `create-branch`. Queries: `status`, `recent-commits` |
| file | 3 facts, 8 requests, 1 query | Fact: `file-closed`. Query: `open-files`. Point: `[[viewer]]` |
| agent | 17 facts, 6 requests, 3 queries | Facts: `plan-updated`, `file-edited`. Query: `sessions`. Points: providers, turn renderers |
| workspace / canvas | 13 + 8 facts, 13 + 8 requests | Fact: `panel-focused` |
| attention | 2 facts, 3 requests, 1 query | Point: notify rules |

## 6. Contract inconsistencies

| Finding | Where |
|---|---|
| Two names per extension: `dev.mozaic.x` keys `settings.toml`, and the daemon looks settings up by `mozaic:x` | `extensions/devtools/src/reactor.rs:18`, `crates/mozaicd/src/terminals.rs:288` |
| Stream names follow their package, except workspace's `mozaic:workspaces` | `app/src/renderer/atoms.ts:151` |
| Exact version pins on other packages | `wit/scratch.wit:57-58`, `claude.wit:34,38`, `git.wit:41`, `agent.wit:425` |
| Only agent and devtools read their own settings in WASM | `agent/src/reactor.rs:48-69`, `devtools/src/reactor.rs:105` |
| Defaults written twice | `agent/src/reactor.rs:25` vs `extensions/agent/mozaic.toml:13`; `crates/mozaicd/src/terminals.rs:30` |
| The `new-panel` enum duplicated | `wit/terminal.wit:123-127`, `file.wit:78-82` |
| `pixels` is u8 in one package and u16 in another | `wit/terminal.wit:135`, `canvas.wit:131` |
| Three async styles: reply later (git, agent `set-option`), reply now plus progress facts (devtools build), reply now after blocking file I/O (file) | each reactor |
| Errors after `emit`: `eprintln!` in agent, git, claude, and devtools; `?` in canvas, scratch, workspace, and file | each reactor |
| Agent's cfg gates differ from the rest; agent, terminal, and catalog have no `build.rs` | `extensions/agent/src/lib.rs:1-15` |

## 7. Authoring today

What a newcomer meets, for the flows in Release 1:

- **No guide and no scaffold.** `README.md` covers repo checks only, and the `AGENTS.md` idea is unbuilt (`docs/backlog.md:180`). A new extension starts by copying `extensions/attention` (136 lines of Rust, 25 of `Cargo.toml`, 5 of `mozaic.toml`, 80 of WIT).
- **WIT lives in the shared `wit/`.** Only claude's is beside it (`extensions/claude/wit/claude.wit`, built with `build_script_beside`). `use mozaic:ui/...` would generate but not resolve at load, since `ui.wit` isn't shipped beside built extensions.
- **The build:**
  - `scripts/build-wasm` builds every fixture and extension in turn, with no per-extension flag (`scripts/build-wasm:24-74`).
  - The reactor feature must be spelled `reactor = ` because the script greps for it (`:48`).
  - `folds.wasm` is required even with no folds (`crates/mozaicd/src/extensions.rs:184`).
  - You need the Rust toolchain with `wasm32-unknown-unknown` and `wasm32-wasip2`, plus `wasm-tools`.
- **Loading:**
  - The daemon reads only `MOZAIC_BUILTINS`, or `target/extensions` in dev (`crates/mozaicd/src/paths.rs:38`).
  - Hot reload polls every second and reloads after a second of quiet (`server.rs:132,178-215`).
  - Removing an extension needs a restart (`core.rs:118-126`).
  - Reactor stderr goes to `<data>/logs/<pkg>.log` (`crates/mozaic-host/src/reactors.rs:1054`).
- **Tests:**
  - `mozaic test <folder>` runs `build-wasm` and then `cargo test --include-ignored`, inside the checkout only (`bin/mozaic/main.rs:75-80,102-122`).
  - Tests that load built WASM are `#[ignore]`d.
  - The D69 fold properties run only for terminal (`crates/mozaic-fold-test/tests/terminal.rs`).
- **A shape change** means bumping the version, copying the old WIT to `wit/history/`, writing an upcaster, updating every other package's pin, regenerating `app/src/generated/` (golden at `crates/mozaicd/tests/daemon/app_types.rs`), and editing the window code by hand.
- **The Extension builder:**
  - It lists counts with no actions (`extensions/devtools/src/reactor.rs:48-64`).
  - Build runs one shell command and keeps only the last line of output (`:73-96,103-138`).
  - The catalog carries counts, not names, docs, dependencies, or folders (`wit/catalog.wit:4-13`).
- **Settings:** the screen draws every extension's WIT well. Daemon-level keys (`[terminal]`, `[retention]`, `[folds.*]`) don't show, and there's no way to open `settings.toml`.
