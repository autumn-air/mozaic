# 0012 Terminal panel model

Status: accepted · Covers: D25, D26, D112, D150, D171

## Context
I want native-quality terminals that don't *feel* like a terminal application.

> "A 'terminal application' feels horrible to me."

## Decision
- **D25:** The terminal panel must lose:
  - text-wall output (wanted: blocks that collapse, copy, search, and re-run)
  - primitive input (wanted: a real editor with mouse, multi-line, and menu autocomplete)
  - monospace-everything (wanted: tables, JSON trees, clickable paths)
  - no visual hierarchy (wanted: prompt, command, output, and errors visually distinct)
- **D26 (exploring):** three candidates in the mock:
  1. **Blocks + raw fallback:** commands are rich blocks, and full-screen TUIs drop into a classic grid.
  2. **Notebook:** editable, re-runnable cells saved as a document.
  3. **Prettier grid:** a classic VT grid with better type and chrome.
- **D112 (slice 2):** **Claude mode is an input of its own, not a text prefix.** Typing `@` at an empty shell prompt swaps the terminal's input row for an "@ Claude" field, and the composer gets a purple outline. ⏎ sends to the agent in the shell's folder, ⇧⏎ adds a line, ↑ and ↓ walk earlier prompts. Esc, or Backspace on an empty field, returns to the shell, and Esc keeps any unsent text for the next `@`. The mode stays after a send.
  - `@` switches only while zsh's input is empty. zsh reports that (OSC 6973 `empty-input`) from `precmd` and on each redraw, and frames carry it. Anywhere else, such as inside a command or a running program, `@` is ordinary text.
  - Typing `@ question` into zsh and `| @` pipes still work.
- **D150 (2026-11-13):** **Auto-chapters group a terminal's commands and Claude turns in Detailed,** settling the round 1 open items.
  - **Where chapters break:** when a command or turn runs in a folder outside the chapter's (a subfolder of it, or your home folder, doesn't count), when the shell restarts, and after a break longer than Settings → Terminal → Chapters → Break after (15 minutes), shown as "stepped away · 25m". Branch and ticket breaks wait for the stream to remember branches.
  - **What a collapsed chapter shows:** its folder's name, then what ran and when: "4 commands, 3 failed · 1 Claude turn · 11:11 AM–11:12 AM".
  - **What's open:** only the latest chapter, or every one with Open set to All. A chapter you open or close stays that way. `?` search opens the chapters with a match and hides the rest.
  - Compact and Raw stay flat, as the mock has them. Blocks and turns now carry `started-at`, from their event's time.

- **D171 (2026-11-16):** **One prompt line above the input says where the terminal is, what's running, and how you're viewing it,** as the mock drew it. The left reads as one sentence, host › folder › branch; the right holds what's running and the view. Every segment looks the same (quiet text, ▾ when it has a menu) and works the same (click opens its menu), and a problem shows once under the line. The segments are items in the terminal's places (D172): `mozaic:terminal/prompt.where` and `mozaic:terminal/prompt.status`. This replaces the strip of chips under the input.

## Consequences
- Options 1 and 2 need shell integration to detect command boundaries, plus a VT engine underneath for full-screen apps.

## Feedback log
- **2026-11-13: D150, auto-chapters.** Built after the 2026-11-12 list, from the mock's chapters and round 1's "Auto-chapters: break on cwd, branch, or ticket changes". The three open items each became a rule with settings: where chapters break (folder, shell restart, break length), what a collapsed header shows (folder, counts, failures, time), and whether only the latest opens.
- **Round 1, 2026-11-02.**
  > "I like this mode the most for terminals, but lets iterate more on how this actually looks and functions."
  - **Blocks + raw fallback** is now the front-runner for D26.
  - Second pass on Blocks:
    - two-line headers (command, then cwd and duration)
    - a one-line summary when collapsed
    - a red edge on failed blocks
    - a Rich/Raw toggle on each block (raw output gets line numbers)
    - live streaming on re-run, with elapsed time and Cancel
    - vim takes over the block and hands it back on exit
    - a cross-link from the failing test to its git status row
    - a filter bar (All, Failed, stack, git, npm)
    - sticky block headers and a pinned composer
    - keyboard control on a focused block (j/k move, Enter collapse, r re-run, t raw, s send, c copy)
  - Open questions: should the composer stay pinned or sit inline? Is per-block raw enough, or should there also be a global "all raw" switch?
- **Round 1, 2026-11-02: one switch.**
  > "I don't know how often I'm using a terminal just by itself. It's mostly claude nowadays… I would either want *all* of this fancy stuff here, or none at all, and I want an easy toggle switch."
  - **D26 accepted:** each terminal has a single **Plain / Rich** switch in its header (⌘\). Each terminal remembers its own setting.
    - Plain is the prettier grid with nothing clickable.
    - Rich is the full Blocks mode.
  - Per-block Raw buttons are gone; the switch replaces them. This also answers the earlier "global raw" question.
  - Notebook is dropped as a terminal mode. If it comes back, it's a document type.
  - New shells default to Plain. Open: is that the right default? Still open from before: pinned or inline composer in Rich mode.
- **Round 1, 2026-11-02: switch placement.**
  > "I want this plain / rich toggle to exist at the bottom."
  - The Plain/Rich switch sits in the bottom bar, in the same place in both modes:
    - Rich: in the composer's prompt line
    - Plain: in a matching sticky footer under the grid
  - The ⌘\ shortcut is unchanged.
- **Round 1, 2026-11-02: hybrid direction, parked.**
  > "Maybe *some* commands I want to look prettier, but I like the density of a terminal… a default of 'rich / raw', but I like the idea of a toggle on each command… I'm honestly kind of imaging this is how I would interact with the agent too… The way that terminals and agents interact deserves its own dedicated session."
  - Direction to explore later: a hybrid stream.
    - A global default of Plain or Rich, overridable per terminal.
    - Dense raw text by default, with individual commands flipping to Rich in place.
    - Optional rules per command, e.g. always render `stack status` and test runs as Rich.
    - The agent uses the same stream: prompts, tool calls, diffs, and plans are richer block types.
  - **Parked** for a dedicated "terminals × agents" session. The mock keeps the current switch until then.
- **Round 1, 2026-11-02: four directions for Agent & terminal.**
  > "Lets come up with some more options for terminal/agent stuff. Give me some mocks for a 'Agent & terminal' and give me some different options."
  - The new **Agent & terminal** scene mocks four directions on the same data (the failing Cancel test, the redirect, the fix):
    1. **Split pane:** shell on the left, Claude on the right. "Send to Claude →" on a block drops it into the conversation as context.
    2. **One stream:** Claude replies are blocks in the terminal stream. **@** switches the input to Claude. Each command remembers Rich or Raw on its own (the hybrid idea).
    3. **Claude drives:** the conversation is primary. Commands Claude runs appear as blocks inside it. **Take over the shell** pauses Claude while you type.
    4. **Terminal + drawer:** a plain terminal. A Claude drawer follows the block you click and offers actions about it. **⌘J** toggles the drawer.
  - The terminals × agents session will pick from these.
- **Round 1, 2026-11-02: more ways to try Rich.**
  > "Give me some more options to try out for this. Different ways of visualizing this information, making it look nice, different toggles… I'm not totally liking this at the moment."
  - Rich mode now has toggles to try:
    - **Layout:** stacked · list + output · timeline
    - **Density:** comfortable · compact · headers only
    - **Output:** rich · raw + color · side by side
    - **Status:** edge · chips · dot gutter
    - **Failures:** inline · pinned on top
    - **Input:** bottom bar · inline prompt · floating
    - **Look:** app · classic dark · paper
  - Waiting on Autumn's picks.
- **Round 1, 2026-11-02: One stream is the favorite; six variations.**
  > "I love the option of one stream. Give me some more options that play with this idea."
  - **One stream style:**
    - **Pipe to Claude:** `| @ question` attaches the answer to the block.
    - **Ghost next step:** a dim suggested command; Tab runs it, Esc skips it.
    - **Block threads:** a collapsible conversation under any block.
    - **Margin notes:** Claude's notes in a gutter beside the blocks.
    - **Chapters:** related runs folded with a one-line summary.
    - **Shared prompt:** you and Claude type into one prompt with author tags; Claude's commands wait for your ⏎.
- **Round 1, 2026-11-03: One stream is the direction; its styles are layers.**
  > "Lets bake 'one stream' as the direction here. Get rid of the other 'split pane', 'claude drives' and 'terminal drawer' options." · "There will definitely be several of these that I end up going with here."
  - The session switcher is **Terminal · One stream · Claude**. Split pane, Claude drives, and Drawer are removed.
  - The six styles are now **independent layers** you can stack: Pipe to Claude, Ghost next step, Block threads, Margin notes, Chapters, Shared prompt.
  - With every layer on, the overlaps show up. Threads and margin notes both carry commentary. Ghost step and shared prompt both propose the next command. Chapters change what "latest" means. Which combinations to keep by default is still open.
- **Round 1, 2026-11-03: Chapters is a keeper.**
  > "I LOVEEE chapters here omg it's awesome. Will have to fine tune this."
  - **Chapters** is now on by default in One stream. The other layers stay optional.
  - Still to fine-tune:
    - where chapters break: per agent turn, per task, or after a time gap
    - what a collapsed header shows: summary, block count, pass/fail
    - whether only the latest chapter auto-expands
- **Round 1, 2026-11-03: talking to Claude is a prefix, not a mode switch.**
  > "Instead of switching between 'shell' and 'claude', what if, if I begin with @, it just switches to claude mode until I get rid of the @ symbol. Every message after a 'claude' defaults to including @."
  - Start the input with **@** and it becomes a Claude message (purple chip). Delete the @ and you're back in the shell.
  - After you send to Claude, the next prompt is pre-filled with "@ ". Running a shell command clears that default, so the next prompt starts plain.
    - **Replaced (slice 2, 2026-11-09):** by D112. `@` opens a separate Claude input that stays until Backspace, so nothing is pre-filled.
  - The separate shell/Claude toggle is removed.
- **Round 1, 2026-11-03: Pipe to Claude is a keeper.**
  > "LOVE being able to pipe to claude."
  - Pipe is on by default, alongside Chapters.
  - Open: piping a selection inside a block (one test row, one JSON key) as well as whole blocks.
- **Round 1, 2026-11-03: four built-ins, threads on demand, more options.**
  > "I love block threads, ghost next steps, chapters, pipe to claude. Lets bake these in, and give me some more options to toy with." · "I want block threads to only happen if I click '+ Thread' next to the rich toggle."
  - **Built in:** Pipe to Claude, Ghost next step, Chapters, and Block threads.
  - Threads exist only when you click **+ Thread** next to a block's Rich/Raw toggle. None start open by default.
  - **Options to try:**
    - Margin notes
    - Shared prompt
    - **Pinned blocks:** dock a block at the top
    - **Re-run diff:** "failed 1 → 0", not a fresh wall
    - **Auto-chapters:** break on cwd, branch, or ticket changes
    - **Thread digest:** a folded thread shows a one-line summary (on by default)
    - **Watch blocks:** re-run on file change, with the block updating in place
    - **Ghost from:** Claude's plan, history, or both, each with a confidence hint
- **Round 1, 2026-11-03: the ghost lives in the input.**
  > "Lets just have the ghost show up in the input box when its focused. I can hit the right arrow to complete it. If its in claude mode, it's a claude prompt. If its in shell mode, its a shell command."
  - Ghost suggestions are no longer blocks in the stream. They appear as dim completion text in the input, only while it's focused, and **→** accepts them.
  - The suggestion follows the mode:
    - shell mode suggests a command
    - **@** (Claude mode) suggests a Claude prompt
  - The input shows where the suggestion came from (plan or history) and how confident it is.
  - **Ghost from** (plan, history, or both) still applies.
- **Round 1, 2026-11-03: diff on demand.**
  > "Love the idea of a diff, but again, give it as a button."
  - The Re-run diff option is removed. A re-run block has a **Diff vs last run** button that appears on hover and shows what changed: failed 1 → 0, passed 41 → 42, time.
  - Pattern to follow: show an insight on request, not by default. (Same idea as + Thread.)
- **Round 1, 2026-11-03: the stream is the terminal; no modes, no toggles.**
  > "'one stream' is just how terminal/claude work. it IS the terminal. there's no toggles here" · "dont show me whats baked in"
  - The Terminal / Claude / inline mode switcher and ⌘. are gone. There is no "built in" list or legend.
  - Baked in: auto-chapters, thread digest, ghost suggestions from both Claude's plan and history, path previews, and pinned blocks.
  - Options still being tried sit in a collapsed **Mock only** strip, each with its description shown: Save as recipe, Flag lens, Done pings, Secret guard, Context meter, Time gutter. Removed: Margin notes, Watch blocks, Shared prompt, Branch breadcrumbs.
- **Round 1, 2026-11-03: talking to Claude from the input.**
  > "typing '@' replaces the @ sign with the '@ claude' chip. deleting it puts it back to shell" · "starting with / opens the claude command stuff"
  - **@** on an empty input becomes an "@ Claude" chip; Backspace on an empty input removes it. Sent messages never show the @. After a Claude message the chip stays.
  - A leading **/** opens Claude commands and recipes. Picking one sends it to Claude. Esc keeps the text as a shell command.
  - Recipes are a library: grouped by category (Stack, Tests, Git, Builds, Saved) and searchable by name, description and tags. Saving a chapter suggests a category.
  - One hint at a time: unfocused shows the placeholder; focused shows the ghost; typing hides both.
- **Round 1, 2026-11-03: blocks.**
  > "for the love of god, please show the path every single time" · "the actions here are desperate for a vertical 3 dots" · "each pin would be it's own separate chip"
  - Every block shows its directory; the prompt shows directory and branch. The branch is a dropdown owned by the git extension: switch, or create a new branch.
  - Block actions live in a **⋮** menu and on right-click: + Thread, Pin, Diff vs last run, Re-run, Copy output, Pipe to Claude, Send to Claude as context. Git status blocks add a **Git ›** submenu (Stage all, Commit…, View diff) from the git extension.
  - Each pinned block is its own chip above the input; clicking it opens its chapter and flashes the block.
  - Path previews float above the page and don't fight scrolling.
  - **Compact** (in the stream) drops chapter groups into one list, strips block chrome, and shows threads only on hover.
  - Claude's plan appears inline at the point Claude proposed it.
- **Round 1 (late), 2026-11-03: how dense the stream is.**
  > "there's 3 toggles. 'Compact', which works the way it currently does, 'Raw' - which is compact AND everything is raw, and 'Detailed'" · "I just want this to be a button that switches between 3 states. I know it's bad UI, but I Dont care" · "at least COLOR the output of raw" · "raw also gives a very rough looking view of claude's output"
  - One button next to the branch selector cycles **Detailed → Compact → Raw**.
  - **Detailed:** chapters, the path above each block, and the time gutter (timestamps, "stepped away" marker).
  - **Compact:** no chapter groups, lighter blocks that keep their terminal-colored box, and threads that show only on hover. The path appears only when a command ran outside the prompt's folder.
  - **Raw:** Compact plus raw output. The path is a prompt prefix on every command. Raw output is colored (errors, passes, warnings, paths, strings, numbers), and Claude reads like Claude Code's terminal view: ⏺ markers, colored diffs, numbered clickable options.
- **Round 1 (late), 2026-11-03: block chrome.**
  > "the exit numbers don't really work here. if it's an error, put a error badge … at the top right" · "would love the ability to collapse any command/claude output and just show the command" · "i want three dots on the right here for actions"
  - No exit codes. A failed command gets an **Error** badge at the top right (exit code on hover), hidden in Compact.
  - Any block or Claude turn folds to one line (▾/▸). The prompt row's **⋮** holds Fold all / Unfold all.
  - Pins and live ports sit in one slim strip **below** the input. Pins have a ⚲ and an accent outline; ports are a plain status dot.
- **Round 1 (late), 2026-11-03: input modes.**
  > "I want this as ? in the input box. same rules as the @ rules"
  - Three prefixes on an empty input, each becoming a chip that Backspace removes: **@** Claude, **/** skills, **?** search. Search fades non-matching blocks; ⏎ / ⇧⏎ jump between matches.
  - Only one of placeholder and ghost is ever visible; one function decides.
- **Round 1 (late), 2026-11-03: baked in vs. still trying.**
  - Baked in: Flag lens, path previews (floating, scroll-safe), smart folding (clickable "… N lines folded · show"), slow-command hints, live ports, pop out to canvas, done notifications (as ordinary notifications).
  - **why?** on a slow command opens a thread asking "Why did `X` go from Y to Z seconds to run?"
  - Still mock-only, undecided: English → command, Pre-flight, Env diff, Your notes, Flaky detector, Block links, Broadcast, Checkpoints, Hand-off summary, Secret guard, Context meter.
- **Round 1 (late), 2026-11-03: one dialogue, and search that filters.**
  > "I want ONE dialogue to show if I keep asking claude something" · "search should hide the commands that dont include that specific search criteria"
  - Back-to-back asks to Claude stay in one dialogue block ("Claude · 4 asks"). A shell command in between starts a new one.
  - **?** search hides blocks and Claude turns that don't match, drops chapters with no matches, opens the ones that do, and shows "Showing 2 of 6 commands matching …". Clearing it restores everything.
- **Round 2, 2026-11-03: the mock-only options are dropped.**
  > "drop the rest of the 'mock only' ones"
  - Dropped: English → command, Pre-flight, Env diff, Your notes, Flaky detector, Block links, Broadcast, Checkpoints, Hand-off summary, Secret guard, Context meter. The "Mock only" strip is gone from the mock.
  - Everything else in the stream stands as designed for a first pass.
- **M2 feel test, 2026-11-03: `clear` starts a new session.**
  > "I expect clear to give me a new sesson & claude session"
  - In Mozaic, `clear` records `stream-cleared`. The stream starts over at a "New session · time" divider, and the current Claude session ends, so the next `@` opens a fresh one in the current directory. The events before the clear stay in the log, and their output stays under normal retention: 30 days from when it was last opened (D77, ADR 0019).
    > "I think a clear should start a new terminal session as opposed to just deleting the blocks immediately"
  - Open: whether ⌃L, `reset`, or a menu action should do the same, and whether older sessions get a "Show earlier sessions" way back.
  - **Settled when built (slice 2, 2026-11-09):** a clear is a `cleared` terminal session (ADR 0017), not a `stream-cleared` fact. zsh doesn't run a line that's exactly `clear`: it adds it to history and sends OSC 6973 `clear`, and the daemon logs the session in the shell's folder. The window draws from the new prompt down, so the screen needs no clearing. The stream starts at a "Cleared · time" divider once you've scrolled back that far. The agent reacts to that session and ends the terminal's Claude session with "the terminal was cleared", which interrupts a running turn and drops its ask.
- **M2 feel test, 2026-11-03: auto-collapse older blocks.**
  > "I wouldnt mind a setting where it's like "Auto-collapse blocks after N". Like... maybe I really only want to, at default, see the latest 3 blocks."
  - Setting (gear in the title bar): **Keep the latest N blocks open**, default 3, where 0 turns it off. Older command and agent blocks collapse to their headers. A block you open or close yourself keeps that state. The spike stores the setting per window; in M3 it becomes a real setting.
- **Slice 1, 2026-11-06: type-ahead echo stays in blocks.** Keys typed while a command runs are echoed into its output, then shown again at the next prompt (A2.2). Three options were offered: keep it, strip the echo of the user's own keys, or hide it in the block view but keep it in Raw. Autumn chose to keep it, as every terminal does, and revisit after daily use. Stripping needs a heuristic that tracks the terminal's echo mode and matches bytes, and it can cut real output from a program that prints input back, like `cat` or a `read` prompt.
- **Slice 2, 2026-11-09: D112, Claude mode is its own input.**
  > "I want a "terminal mode" versus "claude mode" that feels less like just a text "@""
  - Two options were offered: keep the line in zsh and have the window draw a mode chip, or give the window a real input of its own. Autumn chose the window's input. It matches the mock's "@ Claude" chip, edits like a text field, and stays in Claude mode after a send, which replaces the planned "@ " prefill.
  - **Settled when built:** a `line-init` hook was tried first for the empty-input report, but it made the autosuggestions plugin wrap the user's own `zle-line-init` widget, and the shell-parity test caught the extra function. `precmd` reports instead. Any key the window sends counts as "not empty" until the next frame, so a quick `l@` stays text.
  - **Fixed in the feel test, 2026-11-09:**
    > "I broke it"
    - A key that changed nothing at an empty prompt (an extra Backspace after leaving Claude mode, ←, ↓) left the window thinking the input wasn't empty, so the next `@` went into zsh as text. zsh did report the empty input again, but the frame encoder saw no change and sent no frame. Now every report sends a frame. After Esc, zsh is waiting for the rest of a key sequence and takes the `@` as part of it. That's left as is.
    - Esc in the Claude field was offered as a second way back to the shell, and Autumn agreed ("semms good"). It keeps unsent text, so leaving never loses a draft.
- **Slice 3 feel test, 2026-11-11: less padding inside padding.**
  > "try to avoid this nested padding when possible (or at the very least, have it as a setting)"
  - A terminal's stream nested a padded stream, a card per block, a 34 px indent, and a bordered code box. **`spacing = "compact"`**, now the default under `[extensions."dev.mozaic.terminal"]`, flattens it: blocks are flat sections divided by a hairline, the indent and the stream's padding shrink, code in answers is a borderless tint, and the composer drops its shadow. **`spacing = "roomy"`** keeps the cards.
- **Release 1, 2026-11-16: D171, the prompt line.** Autumn, on the strip under the input (a density button, a This Mac / Docker dropdown, the git chip, and port chips, each looking and working differently):
  > "TBH the whole "chip" thing feels like a hack job. doesn't feel cohesive"
  - Three options were offered: one prompt line above the input as the mock drew it, extended (recommended); the same in the terminal panel's header; or keeping the strip and making it uniform. Autumn said:
    > "a"
  - **Chosen over the panel header,** which saves a line but sits further from where you type, looks different in tabs and the list view, and isn't what the mock drew.
  - **Chosen over a uniform strip,** the least change, but still a row of chips.

