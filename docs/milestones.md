# Milestones

Status: **confirmed** 2026-11-03, at the end of the mock rounds.

| Milestone | Goal | Done when |
|-----------|------|-----------|
| **M0 Discovery** ✓ | Settle what Mozaic is | Every ADR accepted after the mock rounds (done 2026-11-03) |
| **M1 Architecture** ✓ | Decide how it's built | Each item in [architecture-agenda.md](architecture-agenda.md) has an accepted ADR |
| **M2 Spike** ✓ | Test the feel on the chosen stack | A thin app runs one live stream (blocks, @ with one Claude turn) and one markdown panel, and it feels better than cmux |
| **M3 Daily-drive MVP** | Replace cmux for core work | All MVP items below work. Every item is built; the gate's end-to-end tests and 10,000-case properties pass (`scripts/e2e`, D252), and its last item is the daily-use verdict |
| **R1 Release 1** | See, change, and build extensions | The plan's done-when list in [release-1.md](release-1.md): See, Change, and Build work for invited developers, nothing is baked into the app (D152–D167). Slices 1–8 are built (D168–D253); left are the newcomer test, inviting developers, and signing |
| **M4 Workspace model** | Finish how work is organized | Home with Grouped / Pool (graph and list) and the wall ship |
| **M5 ccx + stack console port** | Retire ccx | The stack console and worktree slot manager run as a GUI extension panel |
| **M6 Shareable** | Others can use and extend it | The extension API is documented and stable enough for someone else's extension |

## MVP (M3)

- Free-form workspaces on a canvas (groups, tabs, list view), restored on relaunch
- Daemon-owned shells that survive quitting the app
- The one stream: terminal and Claude together, with @ and ? input modes, blocks, chapters and Detailed / Compact / Raw (the `/` menu is later, D74)
- A markdown doc panel (replaces `cmux markdown`)
- The command palette
- Notifications: rail badges, hover popovers and the Inbox
- Extension hot reload (D57)

The plan, its slices and their order: [mvp-m3.md](mvp-m3.md).

Not in the MVP: the stack console (M5), Home's pool graph and the wall (M4).

## Why this order

- **Architecture before the spike** so the spike is built on the real stack and isn't thrown away. (Changed from the original plan, which had the spike first.)
- **Workspace model before the ccx port**, because Home and the wall are how work stays organized once there are many workspaces.
- **Release 1 before M4 and M5** (2026-11-13, ADR 0026): M6's goal, others using and extending Mozaic, comes first, as polished flows for seeing, changing, and building extensions. Home and the stack console follow, and the stack console becomes an ordinary extension built through those flows.
