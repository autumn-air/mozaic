# 0015 Stack and process model

Status: accepted · Covers: D38, D39, D40, D75, D76, D80, D82, D84, D146

## Context
ADR 0006 already requires a daemon that outlives the UI. The architecture agenda asks which stack the backend and frontend use.

> "I basically want the backend to keep track of everything that the frontend could possibly need."

## Decision
- **D38:** **The backend is a Rust daemon (`mozaicd`) that owns all state:** PTYs, terminal grids, Claude sessions, workspaces, the panel pool, and the event log. It keeps running when the UI closes.
- **D39:** **The frontend is TypeScript + Effect in Electron.** It renders state from the daemon's event stream and sends intents back over a WebSocket. It owns no state the daemon can't rebuild.
- **D84 (slice 1):** **The window's UI is React, with Effect Atom for state.** Live-query answers and protocol messages become atoms through Effect 4's official React binding (`@effect/atom-react`), and the React Compiler skips needless re-renders. The live terminal grid stays a Canvas 2D drawing (P4.2), outside React. An extension's `frontend.js` (D42, D56) gets an element to mount into and returns a cleanup function, so it can use any framework or none.
- **D80 (slice 1):** **Windows reach the daemon over a Unix socket only the user can open.** `mozaicd` listens on `~/Library/Application Support/Mozaic/mozaicd.sock` (under `$MOZAIC_DATA_DIR` when set), mode 0600. File permissions are the whole check: there's no port, no token, and nothing a browser can reach. The renderer can't open a Unix socket, so Electron's main process connects (`ws+unix://`) and relays messages and frames to the window over a `MessagePort`. The CLI and other local clients connect to the same socket.
- **D82 (slice 1):** **The app starts the daemon when it isn't running, and the daemon keeps running.** Electron's main process checks the socket at launch and, if no daemon answers, spawns `mozaicd` detached in its own session, so it outlives the app. It stops on `mozaic stop` or at logout. One daemon runs at a time: a second one finds the first answering on the socket and exits. Nothing restarts a crashed daemon until the app opens again. Slice 4's PTY holder is what keeps shells alive across daemon restarts.
  - **A window that loses its daemon says so and offers to reconnect** (settled in slice 1). Main tells the window when the connection drops, and the window shows "mozaicd stopped · Reconnect" in place of the prompt. Reconnect starts the daemon if none answers, then reloads the window, which reattaches to the same stream through the usual path. Nothing reconnects on its own, so `mozaic stop` really stops.
- **D75:** **Bun handles the TS workspace:** installs, scripts, and bundling (`bun build`). Electron and vitest still run on Node. TypeScript 7's native `tsc` typechecks, and Biome lints and formats.
- **D40:** **The daemon will expose an MCP server** (not in the MVP), so agents running in Mozaic can query and act on panels, blocks, and workspace state.
- **D146 (2026-11-13):** **Mozaic's MCP server is `mozaic mcp`, a stdio server the agent starts for each Claude session,** which settles how D40 is built.
  - It speaks MCP over stdin and stdout and reaches the daemon through its socket like any other client (D80), so there's still no port and no token.
  - The agent extension passes it in every session it starts or resumes, with the session's terminal as `MOZAIC_TERMINAL`. Reactors learn the daemon's socket and the CLI's folder as `MOZAIC_SOCKET` and `MOZAIC_BIN`.
  - The first tools mostly read: `list_panels`, `recent_commands`, `command_output`, `open_file`, and `git_status`. Claude asks before using them, as it does for any MCP tool. Since D149, `git_status` is the git extension's `git_current_repo`, and the server runs as two parts, reads and actions.
  - Settings → Agent → Mozaic tools turns them off.
- **D76:** **The daemon is a hybrid: a synchronous core with an async edge.**
  - **The core crates stay synchronous** and each runs on its own thread behind a channel: `mozaic-log`, `mozaic-vt`, and the fold host. The latency-critical path (PTY, then VT, then frames) never waits on an async scheduler.
  - **tokio lives only in `mozaicd`:** the WebSocket server, the health endpoint, the MCP server later, timers, cancellation, and reactors on wasmtime's async API, with epoch yields.
  - The two sides meet at channels. Code on the runtime never makes a blocking call.
  - **Settled in the slice 0 audit: each request to a core crate returns a `Reply`.** The command is sent when the method is called, and the returned `Reply<T>` wraps a oneshot receiver. `mozaicd` awaits it; core threads and tests call `wait()`. There's one method per request, not a blocking form and an async form. A clippy ban on `Reply::wait` inside `mozaicd` checks the rule above.
    - **Built in `mozaic-reply`:** `channel(from)` gives the core thread an `Answer` and the caller a `Reply`, and `Answer::adapt` reshapes what the thread sends. If the thread stops before answering, the `Reply` says which one ("the log's writer stopped before replying").

## Consequences
- A second window or a CLI attaches the same way the first window does.
- Type safety has to work across Rust, WASM guests, and TS. That needs a single schema source (open, next ADR).
- MCP tools need JSON Schemas for their inputs. Typed intents are natural MCP tools if the schema source can emit JSON Schema.

- **Each new component has to pick a side** (D76). Core crates get unit tests and properties without a runtime.
- **The log uses rusqlite on its writer thread** (D76). sqlx is async, so it doesn't fit a synchronous core.

## Options considered
- **Shell:** Tauri (shares Rust with the daemon, lighter) and a hand-written Swift + WKWebView shell (most native chrome). Electron chosen.
- **Daemon concurrency (D76):**
  - **Threads and channels everywhere,** as in the spike. This is the simplest model, but every wait on several sources, timeout, and cancellation is hand-built, and the tokio-based crates (axum, rmcp) need a runtime anyway.
  - **tokio everywhere.** Cancellation and `select!` come built in, but async spreads into the core crates, and a blocking call or a busy task can stall the terminal's latency-critical path.

## Feedback log
- **M1 interview, 2026-11-03.** Backend in Rust, frontend in TS/Effect, a typed event bus with "a LOTTT of events." Shell: Electron. MCP:
  > "I also want the backend to provide an MCP at some point"
- **M3 planning, 2026-11-03: D75, Bun for the TS workspace.** It was chosen over npm with esbuild, which would have matched the other repos in `~/source` and kept one JS runtime in the dev loop. The spike already bundled with `bun build`.
- **M3 slice 0, 2026-11-03: TS 7 + Biome.** It was chosen over two options:
  - **TS 6 + ESLint + Prettier,** which matches my other TypeScript projects. TS 7 ships no JS API, so typescript-eslint would have kept the project on TS 6.
  - **TS 7 + Prettier with no linter.**
- **M3 slice 0, 2026-11-04: D76, a synchronous core with an async edge.** The daemon's concurrency model had never been decided. The spike's threads and channels were a shortcut, not a choice, and the question came up when picking the log's SQLite crate. Three options were laid out with their trade-offs. The hybrid was chosen.
  - Already true before the choice: tokio is in the build through wasmtime-wasi, whose synchronous API runs on an internal tokio runtime. The ACP client runs inside the agent extension (P2), so this choice doesn't touch it.
  - It settles the log's crate: rusqlite on a writer thread.
- **Slice 0 audit, 2026-11-05: each request to a core crate returns a `Reply`.** The audit found `Log` and `FoldHost` blocking on `std::mpsc` replies, which code on the runtime can't call. Three options were offered, and Autumn chose a oneshot that can be awaited or waited on. Then she asked:
  > "for b, what is the point of having append, then? why could it not just be append_async and nothing else?"

  The blocking form was only there for callers without a runtime: the fold host's thread saving snapshots, the VT thread, and tests. One method that returns a `Reply` serves both. The command is sent at the call, not at the first poll, so one emitter's appends reach the writer in call order, and dropping the `Reply` still appends.
  - **Chosen over `spawn_blocking` at each call site,** which leaves the crates alone, but holds a blocking-pool thread for each commit. Nothing catches a call site that forgets it.
  - **Chosen over a bridge thread per crate in `mozaicd`,** which keeps blocking off the runtime by construction. But one thread appending one event at a time loses the writer's batching: 64 emitters would wait about 3 ms each, in a line, instead of 81 ms in all.
  - **The cost:** the core crates depend on a oneshot that isn't tokio's, such as the `oneshot` crate.
- **2026-11-13: D146, the MCP server as `mozaic mcp`.** Autumn put the MCP server seventh in the 2026-11-12 order, then asked for it:
  > "mcp please"
  - **Chosen over an HTTP endpoint in the daemon,** which one process could serve to every session, but which needs a port and a token, against D80.
  - **The protocol is written by hand rather than with `rmcp`:** a tools-only server needs four methods, and the daemon client already existed for `mozaic open`.
  - Checked with Claude Code itself: given the server, it listed all five tools.
- **Slice 1, 2026-11-06: D80, a Unix socket only the user can open.** The spike's daemon listened on a localhost port with no check, so any web page could have opened it and typed into a shell. Three options were offered, and Autumn chose the Unix socket:
  - **Chosen over a localhost port with a secret token and an Origin check,** which lets the renderer connect without a relay, but rests on the token staying secret and on checking Origin and Host every time, and exposes a port to every local process.
  - **Chosen over a localhost port with no check,** which any web page could drive.
  - The cost is one relay hop through Electron's main process, a few KB a frame at 60 fps.
- **Slice 1, 2026-11-06: D82, the app starts the daemon when needed.** Three options were offered, and Autumn chose starting on demand:
  - **Chosen over a launchd agent with socket activation and crash restarts,** which macOS would supervise, but which means installing and removing a plist, separate labels for dev builds, launchd logging, and a call into launchd's API from the daemon.
  - **Chosen over the app owning the daemon as a child,** which would end every shell when the app quits, against ADR 0006.
- **Slice 1, 2026-11-06: D84, React with Effect Atom.** The first options offered were Solid (recommended), plain DOM, React, and web components. Autumn asked what Solid is, then:
  > "have you investigated other web frameworks?"

  The first list had come from memory, not a comparison against Mozaic's needs. A survey of React, Solid, Vue, Svelte 5, Preact, Lit, and plain DOM changed the recommendation to React:
  - **Effect Atom ships with Effect 4,** which the repo uses, and has official bindings only for React, Solid, and Vue.
  - **Speed matters less than it seemed.** The live grid is a canvas whatever the framework, so the framework draws blocks, panels, and menus at human pace, and the React Compiler (stable since October 2025) skips most needless re-renders.
  - **Solid** is faster, but needs its own JSX transform on top of Bun, and 2.0 has been in beta since May 2026. **Vue**'s fine-grained mode (Vapor) is still in 3.6 release candidates. **Svelte 5** has only a third-party Effect binding and needs its compiler. **Preact** and **Lit** have no Effect binding.
  > "lets do react with effect atom"
- **Slice 1, 2026-11-06: a window that loses its daemon offers to reconnect.** An open window stopped working when the daemon restarted, and had to be reopened. Three options were offered, and Autumn chose a Reconnect button:
  - **Chosen over the window restarting the daemon and reconnecting on its own,** which never needs a click, but revises D82 and turns `mozaic stop` into a restart while a window is open.
  - **Chosen over `mozaic stop` closing the windows,** which tells a deliberate stop from a crash, but makes stopping the daemon to update it close your window too.
