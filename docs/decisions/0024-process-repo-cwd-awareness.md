# 0024 Process, repo, and cwd awareness

Status: accepted · Covers: D65–D68, D147

## Context
ccx guesses: it maps processes to cmux surfaces by tty (cmux keeps stale tty records after ttys get recycled) and reads cwd with a batched `lsof`. Mozaic owns every PTY, so it doesn't have to guess. `mozaicd` spawned the shell and knows its pid, `tcgetpgrp` on the PTY's file descriptor gives the foreground job, and agent commands run in processes spawned through ACP `terminal/*`.

## Decision
- **D65:** **Both sources, each owning different facts.** Every fact names its source.
  - **Shell integration** (OSC 133 prompt and command marks, OSC 633;E command text, OSC 7 cwd) is the source of truth for blocks, command text as typed, exit codes, and the cwd at each prompt. Facts: `block.started`, `block.exited`, `session.cwd-changed`.
  - **Process observation** (`tcgetpgrp` on the PTY, `kqueue` `EVFILT_PROC` for fork/exec/exit, `libproc` for cwd, children, and listening sockets) is the source of truth for what's live: the foreground program, the process tree, ports, and cwd mid-command. Facts: `process.started`, `process.exited`, `session.foreground-changed`, `process.port-opened`, `process.port-closed`.
  - Inside `ssh` or `docker exec` without remote integration, the block is labeled with the remote target, and cwd-based features (git chip, local file links) are off for it.
- **D66:** **Shell integration is auto-injected, zsh first.** Mozaic launches zsh with its own `ZDOTDIR`, which loads your real config and then the integration (the way Ghostty and VS Code do it). Nothing to edit. bash and fish come later.
- **D67:** **Git is an extension.** Core knows only cwd. The git extension maps cwd to a repo root (including worktree `.git` files), watches `.git/HEAD`, the index, and refs with FSEvents, emits `git.*` facts when they change, and ships the branch dropdown. It needs a `watch` capability import.
  - **Built (2026-11-12), first version:** `mozaic:git` hears each terminal's `session-started`, `cwd-changed`, and `block-finished`, runs `git rev-parse --show-toplevel` and `git status --porcelain=v2 --branch` in its folder, and logs `repo-seen` on the terminal's stream only when the repo, branch, ahead and behind counts, or changed count differ. Its `current-repo` query feeds a ⎇ chip under the terminal's input, beside port chips, whose menu lists branches (`branches`) and switches or makes one (`switch-branch`, through `git switch`). It runs `git` rather than watching `.git` for now, so a change made outside the terminal shows after the next command.
- **D68:** **Port detection is in the MVP.** When a session's child process starts listening, the daemon emits `process.port-opened { pid, port }`. Blocks get clickable `localhost` chips, and a local stack's services show up without log parsing.
  - **Built (slice 5):** the daemon asks the holder's socket for the holder's pid (`LOCAL_PEERPID`), and once a second walks the holder's descendants, the shell and what it runs, with `libproc` for TCP sockets in LISTEN. A change becomes `port-opened { pid, port, process }` or `port-closed { pid, port }` on the terminal's own stream (`mozaic:terminal` 0.4.0), and the `ports` query lists what's open. The chips sit in a status strip under the terminal's input rather than on blocks, since a server outlives the block that started it. A chip opens `localhost:<port>`, and its Stop sends SIGTERM, only to a pid that is still under that shell. Polling stands in for kqueue for now; it costs one walk of the shell's own tree per second. Asking the socket works for every holder, including ones started before chips existed. Processes an extension starts for a terminal, like the Claude a terminal's agent runs, are scanned too (D145). A holder from the first build sends its shell's pid as a frame, which the daemon now ignores.

- **D147 (2026-11-13):** **A project folder can run in Docker: one container per folder, with the folder mounted at the same path inside.**
  - The folders live in Settings → Terminal → Docker. A terminal whose starting folder is inside one starts in that folder's container, so every terminal opened there joins it. The chip under a terminal's input adds its repo root (or folder) and restarts the shell there, or takes it out and restarts the shell on the Mac. Rebuild container starts the container fresh.
  - The daemon starts such a terminal's holder on `shell/docker/enter.sh`. The script creates or starts the container (`docker run` with the folder and Mozaic's zsh integration mounted at their own paths, `--entrypoint tail … -f /dev/null` so it stays up), then `docker exec -it` a zsh with Mozaic's `ZDOTDIR`. The integration only speaks through the terminal's output, so blocks, exit codes, search, and density work inside. An image without zsh gets a plain shell and a note.
  - The image is the folder's `devcontainer.json` `image` or `build.dockerfile`, otherwise the image setting (`mcr.microsoft.com/devcontainers/base:ubuntu`). Its `forwardPorts` and the ports setting are published. A Compose devcontainer falls back to the image setting, with a note in the terminal.
  - The session's `shell` names the container (`docker:<name>`), which is how the window knows where a terminal runs. `restart-terminal` ends a shell, starts the new one, and hands the windows that were watching to it.
  - Same-path mounts keep the git chip, Files, and file links working unchanged. `mozaic open`, port chips, and Mozaic's MCP tools don't reach inside a container yet.

## Consequences
- No tty matching and no `lsof`. ccx's attribution bugs can't happen.
- Process observation is macOS-specific, which is fine (D4).
- kqueue only tracks each shell's descendants, so the cost scales with what you run, not with everything on the machine.

## Options considered
- **Shell integration only:** no ports, no live labels, and the cwd is stale mid-command.
- **Process observation only:** works with any shell, but blocks, exit codes, and typed command text would be guesses.
- **Install:** you add a line to `~/.zshrc`, or zsh, bash, and fish all in the MVP.
- **Git in core:** faster to build, but fattens the thin core (ADR 0003).

## Feedback log
- **2026-11-13: D147, running a project in Docker.** Autumn described what they had in mind:
  > "I think the idea I had in mind was just the ability to quickly containerize a project. like a simple "run on this machine" or "run on docker" "run on apple containers" or something. Maybe even having claude run from there, too. Or maybe just certain terminals? I want some setting configuration here."

  Four options were laid out with how feasible each is: a per-terminal switch, one container per project, Claude inside the container, and Apple containers. Autumn picked the first two on Docker, then added Claude inside:
  > "A and B on docker for the MVP"

  > "yeah, I fear I want claude in docker to be in MVP"
  - **The switch and the project are one feature,** with the folder as the unit: per-terminal containers would each lose their state and couldn't reach each other's servers.
  - **Folders are a setting, not a fact,** so you can see and edit them, and a terminal reopened after a reboot finds its container again with no new terminal facts.
- **M1 interview, 2026-11-03.** Auto-inject zsh, git as an extension, and ports in the MVP accepted. More detail requested on the sources.
- **M1 interview, 2026-11-03.** Both sources chosen after a walkthrough of one command as seen by each.
- **M2 feel test, 2026-11-03: personal shell preferences stay in the user's config.**
  > "I dont want this to show?? it usually doesnt show in my terminal"

  > "this is a personal setting btw. I dont want this to be baked into the application tiself"
  - Hiding af-magic's right prompt (`user@host`) was briefly a Mozaic default and was reverted. Mozaic doesn't change a user's prompt.
  - Instead, Mozaic identifies itself the standard way (`TERM_PROGRAM=Mozaic`, plus `TERM_PROGRAM_VERSION`), so a user's own `.zshrc` can do what they like inside Mozaic, for example `[[ $TERM_PROGRAM == Mozaic ]] && RPROMPT=`.
  - Rule: Mozaic's shell integration only adds the marks it needs. Anything that changes how a user's shell looks or behaves is the user's call, made in their config.
