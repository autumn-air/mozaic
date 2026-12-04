# 0007 Attention signals

Status: accepted · Covers: D14

## Context
With many workspaces open I get overwhelmed, and I can't tell what needs me. In cmux, ccx and cc-cmux both write to one unkeyed progress slot and have to agree who owns it.

## Decision
- **Core:** any extension can raise a **keyed** signal with these fields:
  - source
  - key
  - severity
  - target (workspace or panel)
  - actions

  Core draws badges and can send macOS notifications.
- **Extension:** the inbox/queue UI that gathers signals and lets me work through them.
- **Built (slice 5, D144):** `mozaic:attention` keeps the signals. Any extension makes its `raise` request (key, severity `bad`/`warn`/`info`/`ok`, title, panel or workspace, and actions that are requests to send) and `clear` request, and the signal is keyed by the asking extension and its key, so no two sources overwrite each other. `dismiss` clears one from the window.
  - **The Inbox** is an action button on the top rail with a count of what's waiting. It opens every signal but the `ok` ones, grouped by workspace with the current one first and the worst first. Each row names its source panel, which jumps to it, and shows its action buttons and ×. Signals on panels already in front of you are left out and counted in one line at the bottom: the tiled tabs when a tab is open, or every panel in the current workspace when its canvas or list is showing.
  - **Each workspace row** shows its count, and hovering or focusing the row shows that workspace's signals.
  - **A macOS notification** announces each new signal that isn't `ok`; it replaced the window's own approval notification.
  - **Updates** is a sidebar app listing the `ok` signals: things that finished.
  - **First sources:** the agent raises "Claude needs your approval: …" with a button per option, and clears it when the ask is answered or cancelled. A terminal command that ran longer than `announce-after` (seconds, 10 by default, 0 for never, in the terminal extension's settings) is announced when it ends: `ok` if it passed, `bad` if it failed.

## Consequences
- No two sources can overwrite each other's state.
- The inbox can be replaced or removed without touching core.

## Options considered
- All extension: nothing would aggregate signals across extensions.
- All core: the inbox's look would be locked in.

## Feedback log
- **Round 1, 2026-11-02.**
  > "This inbox is already so much information. It's hard for me to keep track of them all."
  - One line per signal, grouped under its workspace, with blockers first.
  - Actions appear on hover. The key line is hidden; it's plumbing.
  - Updates that don't need you (e.g. a passing build) collapse into "1 update".
  - Signals already visible in the panels in front of you are left out and counted in one line.
  - Implication for core: a signal can name the panel that already displays it, so the inbox can skip it.
- **Round 1, 2026-11-02: sidebar.**
  > "I just like a right side bar in general that is tuneable. The inbox is just one element that could be added here."
  - The right sidebar is a stack of sections you can add, remove, and reorder:
    - Inbox
    - Claude's question
    - Local stack
    - plan.md
    - Updates
    - Scratch
  - Implication for core: a sidebar-section contribution point, separate from panels.
- **Round 1, 2026-11-02: global and per-workspace sidebars.**
  > "This shouldnt be a group, but rather different spaces… a global side bar, and a 'per-workspace' side bar, that I can easily toggle between. Each can have these custom sections."
  - The right sidebar has a **Global / <workspace>** toggle at the top. Each scope has its own list of sections. Global is the same in every workspace.
  - A workspace with no sections yet shows an empty state with **Start from the global sections**. It does not silently fall back to Global.
  - The inbox's Group dropdown is removed. Signals group by workspace.
- **Round 1, 2026-11-03: notifications on demand only.**
  > "If I hover over a workspace that has notifications, it shows a menu for those notifications. I dont want the notifications shown otherwise" · "I want the button still… it's only when you CLICK it that it does something. … I also want to see what panel the notification is coming from"
  - The inbox is no longer a sidebar section. Hovering a workspace with a badge shows its notifications; the top-bar **Inbox** button opens all of them on click (click again, click away or Esc closes it).
  - Every notification names its source panel with its type tag; clicking it jumps to that panel.
- **Round 1 (late), 2026-11-03: the Inbox button.**
  > "the inbox button should be with the header tho. i.e. right justified from the tabs" · "the 'all notifications' should be categorized by which workspace they're a part of" · "the action button exists all the time on each of the notifications"
  - **Inbox** sits in the window header, right of the tabs. Click only; click away or Esc closes it.
  - All notifications are grouped by workspace (current one first). Every row shows its action button and its source panel, aligned in fixed columns.
  - A long command finishing is just a notification ("Production build finished in 48s"), not a separate "done ping" feature.
- **M2 feel test, 2026-11-03: a waiting approval gets your attention, and nothing approves for you.**
  > "there was a permission request and I had to manually approve claude. YOU SHOULD NOT APPROVE IT YOURSELF!! But it would be nice if you did... something at least"
  - When Claude asks permission and the window isn't focused, Mozaic shows a macOS notification ("Claude needs your approval: …") and bounces the Dock icon. Clicking the notification brings the window forward.
  - Scripted checks never answer permission requests. They announce that they're waiting for you.
