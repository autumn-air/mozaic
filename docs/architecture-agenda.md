# Architecture agenda

These questions get answered after the mock rounds (ADR 0013). Each one becomes an ADR.

1. **UI stack:** native Swift/AppKit/SwiftUI, or web UI in a native shell (WKWebView, Tauri, Electron)? The trade-off is extension authoring in TS (as in ccx) against native feel.
2. **Terminal engine:** libghostty, xterm.js, or SwiftTerm? And how do blocks or notebook cells sit on top of a VT grid?
3. **PTY daemon:** process model, IPC, reattach, and stable surface handles (ADR 0006).
4. **Extension runtime:**
   - language, loading, and hot reload
   - trust model: full power, unlike the cmux sandbox
   - API surface: panels, commands, layout providers, signals, workspace generation, cross-panel selection and actions
5. **Message bus:** how core, panels, extensions, and the daemon talk. Events or RPC? Typed contracts?
6. **State:** the store for workspaces and the panel pool, the layout file format, and persistence.
7. **Claude integration:** Agent SDK / stream-json or TUI + hooks? How does it stay compatible with Claude Code mods and plugins? How is it insulated from Claude's churn (adapter layer, contract tests)? (ADR 0010)
8. **Process, repo, and cwd awareness done natively.** This replaces ccx's lsof + git workaround and tty-based attribution.
9. **Testing strategy:** for core, and for extensions (ccx's injected-seams style).

## Backend and frontend are separate applications

> "This is definitely a backend / front end project. The backend and frontend are DIFFERENT applications essentially and just talk to each other through a websocket or server or something. that way, double the extension fun!!"

- **Backend (daemon):** owns the real state: PTYs, agent sessions, workspaces, the panel pool, git and local-stack integrations, and the MCP server agents call (see the backlog). It keeps running when the UI closes.
- **Frontend:** a client that renders from an event stream and sends intents back ("run this in panel X", "link panel to workspace").
- **Two extension points:** backend extensions add capabilities (git parsing, stack slots, MCP tools, recipe storage); frontend extensions add UI (block renderers, menu items, the branch dropdown). A git extension ships both halves.
- Several frontends could attach to one backend: a second window, a CLI.
- To decide: JSON-RPC or plain event streams; local-only or reachable remotely.

## Event-driven core

> "also for later: but the architecture of the code is DEF gonna be event driven holy shit"

- Almost everything in the mock is already an event: `block.started`, `block.output`, `block.exited`, `agent.asked`, `panel.linked`, `notification.raised`, `chapter.closed`.
- Candidate shape: an append-only event log per workspace is the source of truth. Block state, chapters, thread digests, badges and the inbox are views folded from it.
- The backend publishes events to frontends (see the backend/frontend split above). Extensions are mostly event handlers: git listens for `block.exited` on git commands and emits `git.status`; a stack extension emits `stack.slot.changed`. The context meter is a filter over the same log.
- Replay, undo, "rewind a chapter" and debugging come cheaply from the log.
- Settle early: event schemas and versioning, since extensions depend on them.
