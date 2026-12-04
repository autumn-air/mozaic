# 0017 Terminal emulation in the backend

Status: accepted · Covers: D43, D73, D78, D85

## Context
ADR 0012 needs blocks on top of a real VT grid. The engine can run in the daemon or in the frontend.

## Decision
- **D43:** **The daemon parses PTY output** (libghostty-vt or alacritty_terminal, chosen in the spike) and owns the grid, scrollback, and block boundaries. The frontend renders the grid and blocks it receives.
- **D73:** **The engine is alacritty_terminal, behind a `VtEngine` trait.** It's pure Rust, built with `cargo` only, and Zed's terminal runs on it. Mozaic adds what the library doesn't have:
  - a `vte` pre-parser that catches OSC 133, 633, and 7 and marks block boundaries at the cursor row
    - **Line ids stay stable after scrollback fills** (P1.6; slice 1). alacritty's history is a ring with no public count of lines dropped from the top, so the engine keeps 1,024 spare lines above the scrollback limit, trims back to the limit after every kilobyte of input, and counts what it trimmed. A line's id is that count plus its place in the grid. Two limits remain: one escape that scrolls more than 1,024 lines at once loses count, and a resize that rewraps lines moves the ids of lines above it. A 300,000-line flood takes 41 ms instead of 38 (`cargo run --release -p mozaic-vt --example flood`).
    - **It also takes over synchronized updates** (DEC mode 2026; settled in slice 1). alacritty would hold an update's bytes until it ends, so a mark inside one landed on the wrong line, as a test showed. The engine stops alacritty's holding as soon as an update begins and reports `synchronizing()`. `mozaicd`'s frame tick skips while it's true, up to the same 150 ms timeout alacritty uses, so a window still never sees half an update.
  - binary frame packing from alacritty's damage tracking
  - SGR mouse encoding
    - **Wired to the window in slice 1.** Each frame's flags carry the mouse mode the program asked for, in two spare bits, so the format didn't grow. While a program asks, the window sends it clicks, drags, motion, and the wheel, and Shift selects locally instead, as in other terminals. In a full-screen program that didn't ask, the wheel becomes arrow keys (alternate scroll, on by default as in Alacritty and Ghostty). Two real-tier tests drive this through the daemon to a real zsh (P1.7).
  - key encoding: legacy xterm in the spike, the kitty keyboard protocol in M3. Ported from the Alacritty app (Apache-2.0) or written from the spec
- **D78 (slice 1):** **Block state is kept by a built-in `folds.wasm` for `mozaic:terminal`.** The daemon finds block boundaries (D43) and emits the terminal's facts. A built-in extension in the app bundle (D54) folds them into each terminal's blocks and answers queries about them, like any extension's fold. The same `folds.wasm` holds the upcasters for `mozaic:terminal` events (D47).
  - **One stream per terminal** (D46). A `clear` adds a new session inside it (ADR 0012).
    - **A session says why it started** (settled in slice 1; `mozaic:terminal` 0.3.0): `started` for a terminal's first shell, `restarted` for a new shell on a stream that had one, and `cleared` for a `clear` (slice 2). Windows show blocks back to the last `cleared` session, with a divider wherever the shell changed, so a restart hides nothing. The `sessions` query gives each session's reason and start time. Sessions logged by 0.2.0 upcast to `restarted`.
  - **A block's id is the log `seq` of its `block-started` event,** so ids never repeat, need no counter, and work across streams.
  - **Block output is styled lines, stored in pages of 1,000** (settled in slice 1). Each page is a content-store item (D77) holding 1,000 `output-line`s as JSON Lines, and `block-finished` carries the line count and the pages' references. A window reads only the pages it shows, and Claude gets text by joining a line's runs.
    ```wit
    record styled-run { text: string, fg: u32, bg: u32, flgs: u16, cells: u16 }
    record output-line { runs: list<styled-run>, wrapped: bool }
    ```
- **D85 (slice 1):** **Each frame says where the live area starts.** A finished command shows as a block, so the window draws the grid only from the latest prompt down, or every recent command would show twice. The engine remembers the line of the latest `133;A` prompt mark, and every frame carries that line's row on screen as its `live top` (frame version 3). It's 0 on the alternate screen, before the first prompt, and once the prompt has scrolled off the top.
  - **A block keeps the colors its command was drawn in** (settled in slice 1). When the command starts (`133;C`), the daemon reads its cells off the screen from the input mark (`133;B`), matching them against the typed command (`633;E`) so it stops before a right prompt, and follows a command that wraps onto the next row. `block-started` and `block` carry them as `styled-command: option<list<styled-run>>`. It's none when the screen doesn't show the command as typed, such as a multi-line command, and for blocks logged by 0.1.0.
  - **Generated code for the package comes from a `build.rs`** in the `mozaic-terminal` crate, which `mozaicd` and the built-in fold share. Nothing generated is checked in.

## Consequences
- Reattach is instant and any client gets full screen state. Block detection and search happen server-side, where extensions can see them.
- Raw output is too frequent for the durable event log. Grid updates travel on a separate coalesced binary channel; the log records block boundaries (`block.started`, `block.exited`), not every chunk.
- The frontend needs its own fast grid renderer for full-screen TUIs.
- Kitty graphics (inline images in terminal output) aren't supported. The output kit's `image` node (D61) is unaffected.
- The additions are roughly 1,000–1,500 lines against fixed specs, covered by golden and property tests.

## Options considered
- **libghostty-vt** (briefly chosen as D73): key and mouse encoders, native OSC 133, `RenderState`, kitty graphics. Rejected because it brings in Zig, FFI, and pre-1.0 churn.
- **wezterm-term via git:** pure Rust with semantic zones, the kitty keyboard protocol, and images, but it isn't a published stable crate and its maintenance has slowed.
- **xterm.js in the frontend:** mature and quick to build, but the daemon can't reason about screen state and reattach means replaying bytes.

## Feedback log
- **M1 interview, 2026-11-03.** Backend chosen.
- **M2 planning, 2026-11-03.** libghostty-vt behind a trait chosen over alacritty_terminal (stable, pure Rust, but we'd write key encoding and OSC 133 handling) and over trying both.
- **M2 planning, 2026-11-03.** Switched to alacritty_terminal:
  > "TBH im very weary of using something tihat is written in zig. how much work is it to NOT use it?"
- **Slice 1, 2026-11-06: D78, block state is a built-in fold.** No ADR had said whether the terminal's block state is core code or an extension. The spike kept it in a fold. Three options were offered, and Autumn chose the built-in `folds.wasm`:
  - **Chosen over core Rust code in the daemon,** which is the simplest and fastest. But it's a second way to keep state, with its own snapshots, replay, and read API for extensions, and `mozaic:terminal` would still need a `folds.wasm` for its upcasters.
  - **Chosen over the same fold compiled into the daemon,** which avoids the WebAssembly cost but makes the host support two kinds of fold, one with no fuel limit, memory cap, or hot reload.
  - The cost is about 1–6 µs per call into the fold (P8), small next to the ~3 ms commit. Block state goes through the same queries, snapshots, and upcasts as every extension's, which tests the extension API on the most-used feature.
- **Slice 1, 2026-11-06: Mozaic takes over synchronized updates.** Spike finding P1.4 warned that a mark inside a synchronized update could be stale. A test in `mozaic-vt` confirmed it: the prompt mark landed on line 0 instead of 2. Three options were offered, and Autumn chose taking over:
  - **Chosen over ending the update early when a mark arrives inside one,** which is the smallest change but can show a prompt redraw half-drawn for one frame.
  - **Chosen over leaving it,** which gets block boundaries wrong for any prompt that draws inside synchronized updates.
- **Slice 1, 2026-11-06: block output is styled lines in pages of 1,000.** Three options were offered, and Autumn chose styled pages:
  - **Chosen over plain text pages,** which are the smallest and simplest but lose the colors the spike's blocks kept.
  - **Chosen over the raw bytes the program printed,** which are exact and compact, but need a terminal emulator in every window, a text pass for Claude, and can't be read by line ranges.
- **Slice 1, 2026-11-06: D85, the live area's top travels in each frame.** Three options were offered, and Autumn chose the frame field:
  - **Chosen over a separate message when the top changes,** the spike's way, which keeps the frame format but is a second thing to keep in step with frames, and a second path on attach (A3.3).
  - **Chosen over not cutting the grid,** with a command becoming a block only once it scrolls off the screen, which shows blocks late and leaves recent commands without block actions.
- **Slice 1, 2026-11-06: block headers keep the command's syntax-highlighting colors.** Autumn asked for headers in the terminal's colors. Three options were offered, and Autumn chose copying the colored command off the screen:
  - **Chosen over the shell reporting zsh-syntax-highlighting's `region_highlight` ranges,** which are exact even for multi-line commands, but work only with highlighters that use it, need zsh's style strings translated, and add a shell hook.
  - **Chosen over highlighting commands in the window,** which needs no daemon change, but can't match the terminal: it can't tell a real command from a typo.
- **Slice 1, 2026-11-06: a restarted shell keeps the earlier blocks in view.** Each daemon restart started a new shell, and the window showed only that shell's blocks. Three options were offered, and Autumn chose showing earlier shells' blocks with a divider:
  - **Chosen over treating a restart as the same session,** which needs no window change, but hides that the shell's variables, jobs, and history are gone.
  - **Chosen over waiting for slice 4,** whose PTY holder keeps shells alive across daemon restarts, but until then every daemon change wipes the view.
