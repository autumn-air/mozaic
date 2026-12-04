# 0014 MVP scope

Status: accepted · Covers: D6, D23, D32

## Decision
- **D6:** Day-one panel types:
  - terminal
  - **custom UI panels**
  - **rich documents**

  Diff and browser panels come later.
- **D23:** The first milestone I'd use every day needs:
  - **Claude in rich mode**
  - **workspaces + persistence**
  - a **native-quality terminal** that doesn't feel like a terminal app
- **D32:** Eventually replaces:
  - the **cmux markdown viewer**
  - **ccx + the stack console**, as GUI panels

  The pr-tour/pr-score viewers and spec-tacle/browser aren't required.

## Consequences
- The ccx and stack console port isn't needed for the MVP (milestone M4), so I'll run cmux alongside Mozaic until then.

## Feedback log

- **Round 2, 2026-11-03: the stack console is not in the MVP.**
  > "Lets leave the [stack] console panel out of MVP."
  - The stack console panel stays in M4 (ccx + stack console port). The MVP doesn't need it. It remains in the mock as an example of an extension panel.
- **Round 2, 2026-11-03: MVP and order confirmed.**
  > Chose the current MVP list; architecture before the spike; Home, pool graph and wall right after the MVP.
  - MVP: canvas workspaces with restore, daemon-owned shells, the one stream, markdown doc panel, command palette, notifications.
  - Order: M1 Architecture → M2 Spike → M3 MVP → M4 Workspace model (Home, pool graph, wall) → M5 ccx + stack console port → M6 Shareable. See `milestones.md`.
- **M3 planning, 2026-11-03: how M3 is built** (`mvp-m3.md`).
  - **Built in usable slices, not layers.** Each slice leaves an app you can use beside cmux. The order: foundation, one terminal stream, Claude in the stream, workspaces, survival, palette and attention, then stream polish.
  - **Extension hot reload (D57) joins M3.** The git branch chip (D67), block threads, and ghost suggestions wait until after M3.
  - **The `/` menu is later** (D74), so the MVP's input modes are `@` and `?`.
