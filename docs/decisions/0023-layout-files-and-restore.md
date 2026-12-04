# 0023 Layout files and restore

Status: accepted · Covers: D62–D64, D143, D230

## Context
ADR 0006 asks for restore on relaunch, PTYs that survive, and layouts as files. ADR 0019 makes the event log the source of truth, so a live workspace can't also live in a file.

## Decision
- **D62:** **Layout files are templates.** Live workspaces live in the log. "Save as file" exports a workspace as a template, and opening a template creates a workspace from it (as events). Extension-generated workspaces (ADR 0006) use the same format.
  ```toml
  [workspace]
  name = "Finance UI"
  glyph = "F"

  [[panel]]
  id = "api"
  type = "terminal"
  cwd = "~/source/finance-ui"
  run = "npm start"

  [layout.canvas]   # owned by the layout provider, opaque to core (ADR 0004)
  api = { x = 0, y = 0, w = 640, h = 420 }
  ```
  - **Settled when built (slice 3):**
    - **Where they live:** `.toml` files in `workspaces/`, beside `settings.toml`, so they travel with your dotfiles. Right-click a workspace for **Save as template…**, which names the file after the workspace and asks before replacing one. **+ → From a template…** lists them and opens one as a new workspace. Both are drawn by Mozaic, with no system file dialog.
    - **What a template keeps:** the workspace's name, glyph, and color; each panel as a `[[panel]]` with an `id` named for its folder or file, its `type`, a terminal's `cwd`, and a file's `path` and `view`; its groups by name, color, and members; and under `[layout.canvas]` where each panel sits, which panels and groups are collapsed, and Canvas or List. Paths in your home folder are written with `~`. Tabs and the camera aren't kept.
    - **Opening one:** the window makes the workspace with the template's glyph and color (`mozaic:workspace` 0.5.0, whose `create-workspace` now takes them), starts each terminal in its `cwd` (`open-terminal` takes a folder), types its `run` command, opens each file, and then remakes the groups, folds, and view. Saving never writes `run`; you add it by hand.
    - **The daemon reads and writes the files** and checks a template as it reads it: an unknown key, two panels with one `id`, a group naming a panel that isn't there, or a file with no `path` is refused with the reason, and no workspace is made. A panel of a type no installed extension opens is skipped, and the window says so.
- **D63:** **A tiny separate PTY holder.** A minimal, rarely changed process holds the PTY file descriptors and buffers output while `mozaicd` is down. When `mozaicd` comes back, it reconnects and replays the buffer into the VT. Shells survive daemon crashes and upgrades.
  - **D143 (slice 4):** **One holder process per shell, passing the shell's output and input through its own socket,** as `dtach` and `abduco` do. If a holder crashes, only its shell ends, and `mozaicd` only ever talks to sockets.
    - **Built (slice 4):** `mozaic-pty` sits beside `mozaicd` and is started once per shell, in its own process group, with the shell's folder and environment. It listens on a socket in `pty/` in the data folder (named as D230 says) and keeps up to 1 MB of output while no daemon is connected. It also keeps the last 64 KB it sent and replays it to the next daemon, from the start of a line, so the screen comes back after a restart even when a quiet program like a server holds the terminal and won't redraw. The daemon draws the replay without capturing blocks or answering terminal queries in it, since the daemon before already did both.
    - **When a window opens a terminal** whose holder is alive, `mozaicd` reattaches instead of starting a shell. No new session is logged, block capture resumes at the prompt (or finishes the block of a command that ran through the restart, with the output seen since), and a resize nudge makes the shell redraw.
    - **A daemon stop no longer ends shells;** closing a panel does. A holder exits once its shell has ended and the daemon has heard, after the daemon ends it, or if its socket file is deleted. A shell that ends with no daemon connected waits an hour to be collected.
    - **After a reboot** there are no holders, so the daemon starts a fresh shell in the last folder under "restarted", as before.
  - **D230 (2026-11-20):** **A holder's socket is named by a short hash of its stream,** the first 16 hex digits of its SHA-256, so `pty/<name>.sock` stays within macOS's 104-byte limit on a socket's path. Named by the panel's id, as before, a window's terminal under `~/Library/Application Support/Mozaic` used 103 of the 104 bytes, so a home folder one character longer than Autumn's couldn't open one, and neither could a test window under a temporary folder. SHA-256 rather than Rust's own hasher, whose output may change between releases and would leave running shells unfound. A shell started under its former name is still found and reattached after the daemon restarts; it can't be renamed instead, since a holder ends its shell when its socket file goes.
  - **D64's Re-run, built (slice 4):** a command still running when its shell restarted or ended is marked `stopped` on its block (`mozaic:terminal` 0.4.0) and shows "didn't finish" with **Re-run**, which types it into the shell again. Nothing runs again on its own.
- **D64:** **After a reboot, respawn and resume.**
  - Shells respawn in their last cwd, with old blocks above a "restarted" divider.
  - Agents resume through ACP `session/resume`.
  - Long-running commands (dev servers, watchers) are not re-run. Their block offers a one-click "Re-run".

## Consequences
- Three processes: Electron, `mozaicd`, and the PTY holder. The holder's protocol has to stay stable across `mozaicd` versions.
- The holder's buffer is bounded. A very long daemon outage loses the oldest output.
- Full-screen app state (vim's screen) doesn't survive a reboot. Only blocks and scrollback do.

## Options considered
- **Layout files:** a live two-way mirror of each workspace, or files as the source of truth for arrangements.
- **Daemon restarts:** pass the fds to the new daemon on a planned upgrade (a crash still kills shells), or accept the loss.
- **After a reboot:** show history read-only and respawn on click, or respawn and re-run.

## Feedback log
- **M1 interview, 2026-11-03.** All three recommendations accepted.
- **M2 feel test, 2026-11-03: a restarted shell starts in its last directory.**
  > "the directory of the session always start at ~, not the last one it aws at"
  - The spike now does what D64 already said: the daemon reads the last `cwd` from the folded stream state and starts the new shell there, falling back to `~` if that directory is gone.
- **Slice 3, 2026-11-11: layout files land in slice 3.** Asked whether to build D62 now or after slice 3, with now recommended so the format settles before workspaces hold more, Autumn said:
  > "a"
  - **The window builds and opens a template, and the daemon reads and writes the file,** the way `mozaic open` and Include panel already split the work. A daemon that opened templates itself would also work without a window, but it would need its own copy of every step the window already takes.
  - **Templates live beside the settings and are picked from a list Mozaic draws,** following "menus and pop-ups drawn by Mozaic" and D83's dotfile-friendly settings, rather than a system file dialog.
- **Slice 4, 2026-11-12: D143, how the PTY holder is shaped.** D63 said a tiny separate process keeps shells alive but not how many there are or how output reaches the daemon. Three options were offered, with one holder per shell recommended. Autumn said:
  > "a"
  - **Chosen over one holder that hands the PTYs themselves to the daemon,** with no extra hop for output, but the two would have to agree on who reads at every moment, and a holder crash would end every shell.
  - **Chosen over one holder passing every shell's output through one socket,** but a crash there ends every shell too, and it becomes a bigger program that changes more often.
