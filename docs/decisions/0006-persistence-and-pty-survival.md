# 0006 Persistence and PTY survival

Status: accepted · Covers: D11

## Decision
All four:
1. Restore on relaunch: panels, sizes, and sessions reattached.
2. **PTYs survive app quit or crash.** A daemon owns the processes, like tmux.
3. Layouts are declarative files that can be versioned and shared.
4. Extensions can generate workspaces programmatically (e.g. "spin up stack slot 2").

## Consequences
- A separate PTY daemon process is a fixed part of the architecture. Every panel that references a session needs a stable handle. This fixes ccx's marker workaround.
- Layout files and the live state store need a defined format.

## Feedback log
- **M1 interview, 2026-11-03.** Made concrete in ADR 0023: layout files are templates, a separate PTY holder keeps shells alive across daemon restarts, and a reboot respawns shells and resumes agents.
