# 0010 Claude integration mode

Status: accepted · Covers: D17

## Context
A rich agent UI means not rendering Claude Code's TUI.

## Leaning
**Both modes.** Rich UI via the Agent SDK / stream-json by default, with a "show raw TUI" escape hatch in a terminal panel.

## Concerns to resolve in architecture
- How it works with Claude Code mods and plugins.
- How to keep up with how often Claude changes its services, TUI, and desktop app. Options: an adapter layer and contract tests.

## Options considered
- SDK/stream only: drop the TUI entirely.
- TUI + overlays: keep the TUI and add rich panels beside it, fed by hooks and transcripts.

## Feedback log
- **Round 1, 2026-11-02.** The agent may become "a fancy way of using the terminal": one stream where agent turns are richer block types next to shell commands. This would merge the Terminal and Agent experiences. Parked for the dedicated terminals × agents session (see ADR 0012).
- **Round 1, 2026-11-03: decided. Terminal and agent are one thing.**
  > "I've decided. Terminal and agent will always refer to the same thing. The switcher will just always be an option."
  - **D17 accepted.** There is one **session** type. A shell and its Claude are the same session.
  - The session's header always shows the view switcher: **Terminal · Split pane · One stream · Claude drives · Drawer · Claude**. **⌘.** cycles through them.
  - One stream is the default.
  - The app has two scenes: **Workspaces** and **Terminal & agent**. Opening a Claude or shell panel as a tab opens the same session view.
  - Implication for core: the session is a core primitive (PTY + agent stream + block history). Views are layout providers over it. This is the main input to the architecture discussion.
