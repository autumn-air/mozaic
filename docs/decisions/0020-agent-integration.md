# 0020 Agent integration

Status: accepted · Covers: D50–D52, D74, D91, D92, D95–D97, D99, D100, D104, D105, D107–D111, D114, D121, D123–D127, D129, D132, D148

## Context
ADR 0010 makes a shell and its Claude one session, and ADR 0003 makes agents an extension. This ADR covers how the extension drives an agent.

> "Ideally, I want an "agent" intgration, not claude specifically, but yes, I will be using claude, and wouldnt mind having a claude extension on TOP of the "agent" extension"

## Decision
- **D50:** **A neutral agent extension, with provider extensions on top.**
  - The **agent** extension owns `mozaic:agent`: turns, text, thinking, tool calls, plans, permission requests, questions, and usage.
  - The **claude** extension is a provider. It adds the Claude-only parts in `claude:`, like skills, plan mode, and subagents.
  - Another agent (Codex, Gemini) can plug in later without changing `mozaic:agent`.
- **D51 (revised after P2):** **Agents run commands in their own process. Mozaic renders them and keeps the agent informed.**
  - `claude-agent-acp` runs Claude Code's own Bash and never calls `terminal/*`. Mozaic opts in to `_meta.terminal_output` and renders each command as an agent-tagged block with its exit code.
  - The agent session starts in the shell's cwd. When the shell's cwd or branch changes later, the next `@` prompt carries a short context note ("shell is now in X, branch Y"). The conversation is kept.
  - This is a **setting** ("When the shell moves"). The other values: *stay put* (no note) or *new session* (start a fresh agent session in the new directory). The default is the context note.
  - **Settled when built (slice 2, 2026-11-09):** the setting is `when-shell-moves` (`note`, `stay-put`, or `new-session`) under `[extensions."dev.mozaic.agent"]` (D106). The note still names only the folder, not the branch. *New session* ends an idle session whose folder differs, with "the shell moved to X", when you type `@` there, so the new one is ready by Enter; a prompt sent while a turn runs still goes to that session with a note. A new session in a terminal waits until the one it replaces has logged its end.
  - A tool that runs commands in your own PTY (through the MCP server) is possible later, but not committed.
- **D52:** **The agent extension is an ACP (Agent Client Protocol) client.**
  - `mozaic:agent` mirrors ACP v1 session updates, so translating is close to one-to-one.
  - Claude runs through `claude-agent-acp`, the ACP adapter built on the Claude Agent SDK. **We don't fork it.** If it lags, we contribute upstream or wait. **Mozaic never writes its own agent, adapter, or SDK.**
  - The claude extension carries Claude-only extras through ACP's `_meta` and `_com.mozaic/...` extension methods.
  - Mozaic implements ACP's client capabilities: `fs/*`, so every agent file edit becomes a Mozaic event, and `terminal/*` for agents that use it (Claude doesn't; see D51). It passes Mozaic's MCP server (D40) to every agent.
  - Any ACP agent in the registry (Codex, Gemini, Cursor, …) works without new code.
- **D91 (slice 2):** **A terminal's agent session starts when you type `@` at the start of a line.** The zsh integration notices the line starting with `@` and sends an `agent-wanted` request (D88) once, so the session is usually ready by the time you press Enter. A session costs about 750 MB (probe P9: the adapter 130 MB, Claude Code 462 MB, and the MCP servers your config starts, 159 MB here), so terminals where you never ask Claude anything cost nothing. Typing `@` and deleting it still starts one. An idle session could later stop and resume on demand, which needs Claude's session resume (slice 4).
- **D92 (slice 2):** **Each terminal's agent session gets its own `claude-agent-acp` process,** as each Claude in cmux is its own `claude` process. An adapter that crashes or hangs affects only its terminal, and ending a session ends its process, which frees Claude Code's memory with it. The cost is the adapter's 130 MB for each terminal where Claude is active (P9), on top of about 600 MB for the session itself. One agent reactor still serves every terminal.
- **D95 (slice 2):** **A turn's text streams to windows live and is logged in batches.**
  - The agent logs text at most every 200 ms and at each boundary: a tool call, a permission ask, and the end of the turn. A turn is tens of events, and a restart loses at most the last 200 ms of text.
  - Each piece Claude sends also goes straight to the windows watching that stream as an unlogged live update. It carries its offset in the turn's text, so a window shows the logged text plus the live pieces past it, and drops them once a batch covers them. A window that attaches mid-turn can miss up to 200 ms until the next batch.
  - This applies the terminal's rule to agents (ADR 0017): live output reaches windows unlogged, and the log keeps what has to survive. The live path is generic: a reactor sends typed live updates its WIT declares, which the commands Claude runs can use too.
  - **Settled when built:** a package declares its live updates as records in `interface live`, checked against the WIT like facts and never logged or upcast. A reactor sends one with the `live` import, and the daemon passes it as `live` to every window with a watch on that stream. The agent's `text-streamed` carries the turn, the piece, and its offset in the turn's text in UTF-16 units, which is what a window's JavaScript strings count.
- **D96 (slice 2):** **Claude runs as your own `claude`, with the adapter kept at or behind it.**
  - The claude extension runs `claude-agent-acp` with `CLAUDE_CODE_EXECUTABLE` set to your `claude` from the login shell's PATH (D90). The adapter is installed without its bundled Claude Code. Updating your Claude updates Mozaic's.
  - It uses the newest adapter release built for your Claude's version or older: each adapter pins an Agent SDK 0.3.N, which is built for Claude Code 2.1.N (the SDK's `claudeCodeVersion`). When your Claude updates, the matching adapter installs in the background from npm, with exact versions and no previews.
  - Each session's `session/new` gets a 30 s deadline. If it errors or doesn't answer, a notice shows Claude's message and that session runs the adapter's own Claude Code, downloaded once. Mozaic notifies; it never blocks.
  - The direction matters: in tests and in the issue history, almost every breakage had Claude older than the adapter expects (flags refused at start, hangs, turns that never end, permission rules silently ignored). A newer Claude worked with every adapter tested, back 7.5 months.
  - **Settled when built:** the claude extension finds `claude` on the login shell's PATH and skips cmux's `cmux-cli-shims` folders, since cmux's wrapper adds hooks that report to cmux. It reads your Claude settings through the shell too, because a reactor's WASI filesystem doesn't follow absolute symlinks. The adapter must also be asked for steering with `idleBehavior: "promptRequired"` (D100); without it, an adapter with no running turn starts one itself, outside the agent's turns.
- **D97 (slice 2):** **A provider logs how to start its agent as a fact, and the agent extension starts it.**
  - `mozaic:agent` declares `provider-ready`: the program, its args, the provider's own variables, and the agent and adapter versions. The claude extension works out its command (D96) and logs one. The login shell's environment is added when the process starts and is never logged (D90).
  - The agent extension folds providers and queries the fold when `agent-wanted` arrives. When `session/new` fails, it logs `session-failed` with the agent's message, the claude extension logs a new `provider-ready` for the adapter's own Claude, and the agent retries.
  - A provider logs a fact that `mozaic:agent` declares, so the agent never names a provider and stays neutral (D50). Each event's `source` still records which extension logged it.
  - The log records which Claude and adapter every session ran, so a mismatch can be traced afterwards. Requests between reactors (D86's `replied`) aren't needed for this.
  - **Settled when built:** the agent logs `provider-wanted` each time a terminal's session starts, since a reactor hears nothing at daemon start. A provider reacts by checking itself and logs `provider-ready` only when its command changed, so an updated Claude is noticed at the next `@`, and that session still uses the provider it had.
- **D99 (slice 2):** **A session starts in `auto` when the agent offers it,** as `claude` in your terminal has since 2.1.283 (claude-agent-acp #1533). Right after `session/new`, the agent sets it with `session/set_mode` if the session's offered modes include it.
  - A `defaultMode` in a Claude settings file that applies to the session wins.
  - Adapters changed their own default at 0.101.0, so Mozaic sets the mode instead of leaving it to whichever adapter D96 picks.
  - Tests pin `default` (D93). The mode picker planned for M3 switches a single session.
- **D100 (slice 2):** **An `@` sent while a turn runs steers that turn.**
  - The shell is free while Claude works. A message sent mid-turn goes to the running turn through `_session/steering` when the agent advertises it in `initialize`, and Claude reads it after its current step, as Claude Code's own prompt does.
  - An agent without steering gets it as the next turn, shown as queued under the running one (D74).
  - The turn's logged facts include each steered message where it landed, so the block reads in order.
- **D104 (slice 2):** **A piped command's output reaches the agent as a content reference.** For `command | @ question` (ADR 0009), the daemon stores the block's output as plain text in the content store and sends `prompt` with an `attachment`: the command, its exit code, its line count, how many lines were cut, and the reference. The agent reads it through the reactor host's `read-content` import when the turn starts.
  - The log holds only the hash, so the output expires with block output (30 days from when it was last read, ADR 0019), and a clear keeps nothing longer than that.
  - `read-content` pairs with `put-content`. Any reactor can read content whose hash it can see in facts.
  - **Settled when built:** the excerpt is stored as `block-output`, so the existing sweep covers it. A piped prompt never steers a running turn; it waits as the next turn, so its note shows on its own turn. `turn-started` and the `turn` query carry the attachment (`mozaic:agent` 0.3.0, with 0.2.0's prompts and turn starts upcast to none).
- **D105 (slice 2):** **A piped command sends its first 10 KB and last 40 KB, cut at line breaks.** The middle becomes "… N lines cut …", and a single line too long for either end is cut inside it. The turn's note says how much was cut. The numbers can become a setting with the D51 settings work.
- **D107 (slice 2):** **⌘. stops the running turn, and a running turn shows a Stop button.** Both send `cancel`, which answers a waiting ask as cancelled and ends the turn `cancelled`.
  - ⌘ keys never reach the terminal, so ⌘. never collides with zsh or a program, and it works with vim open. It's the macOS cancel chord.
  - Esc stays with the shell: your zsh uses Esc Esc (thefuck) and Esc chords, and the shell is meant to stay usable while Claude works (D100).
  - **Settled when built:** the Stop button sits beside the turn's status chip, shows "Stopping…" until the turn ends, and shows the reason if the agent refuses. ⌘. listens only while a turn runs. With one terminal per window it stops that terminal's turn; with several panes it will follow focus.
- **D108 (slice 2):** **The agent's options sit in a session bar just above the prompt.** It shows once the terminal has an agent session, with one control per option the agent offers: Claude's Mode, Model, Effort, and Fast mode today.
  - `mozaic:agent` mirrors ACP's config options generically (D52, D74): each is a select, with choices that keep their group and description, or a boolean. `session-started` carries them, `options-changed` logs each new set (ACP sends the whole list, since a model changes which efforts exist), and `set-option` changes one through `session/set_config_option`.
  - A select opens a menu above the bar listing each choice's name and the agent's description, with the current one checked. A description takes one line, cut with "…", and shows in full on hover, since some run to paragraphs (Claude's subagents). A boolean is a toggle. Mode and model show their choice alone; the rest show "Name: choice".
  - It leaves room at its right end for the context meter.
  - **The bar and the prompt share one card** (settled after the first look), styled like the turn cards. The prompt's canvas now leaves the default background clear so the card shows through, and the terminal is narrower by the card's side padding (about 3 columns) so the prompt fits inside it. Full-screen programs keep the terminal background.
  - **Settled when built:** `set-option` replies once the adapter confirms, and a refusal shows in the bar. Session-level updates (mode and options) are now logged between turns too; they were dropped outside a turn before. An option the agent stops offering leaves the bar (Fast mode goes away for Haiku). A menu closes on a pick, Esc, or a click elsewhere (ADR 0005), and focus goes back where it was, usually the terminal. `mozaic:agent` 0.4.0, with 0.3.0's session starts upcast to no options.
- **D109 (slice 2):** **A context meter at the right end of the session bar: a small bar and token counts, with the exact count and cost on hover.**
  - It reads ACP's `usage_update` (tokens used, the window's size, and the session's running cost), logged as `usage-changed` and kept on the session, so it survives a restart. Cost arrives only as a turn ends, so the last one is kept between updates.
  - It turns yellow at a fifth left and red at a tenth, since Claude compacts the conversation near the limit.
  - **Every part is a setting** (D106), and so is every option in the bar: `[extensions."dev.mozaic.agent".context-meter]` switches `bar`, `tokens`, `percent` ("82% left"), and `cost` (shown inline), with bar and tokens on by default; `hidden-options` lists option ids to leave out of the bar. The hover always has everything.
  - **Settled when built:** a window reads an extension's settings with a `watch-settings` message. The daemon answers with the same checked, layered settings the reactor reads and answers again when `settings.toml` changes, so the window never parses the TOML itself. A cost under a cent reads "<$0.01".
  - **Open:** more than the agent's controls may join this row later. When the second kind arrives, decide how an extension adds items to it and how hiding works across them.
- **D110 (slice 2):** **An edit's diff is exact when you approve it and after it runs: Mozaic builds the preview, and Claude supplies the finished patch.**
  - When Claude asks to Edit or Write a file, the agent reads the file and applies the planned change itself (`replace_all` included) to show the real patch with line numbers and context, as Claude Code's own terminal does.
  - When the edit finishes, it takes the patch Claude Code reports in `_meta.claudeCode.toolResponse.structuredPatch`, with Claude's own line numbers.
  - Anything else falls back to ACP's standard `diff` content, turned into a patch and marked inexact so the window hides line numbers it can't trust: a snippet that isn't in the file, a file it can't read, another agent.
  - Each tool call carries its file changes (`mozaic:agent` 0.6.0): the path, `+/−` counts, whether it's exact, and the patch in the content store. Older tool calls upcast to none.
  - **Settled when built:** ACP's `fs/*` doesn't route Claude's edits through Mozaic. Claude Code writes files itself, and the adapter's file methods only pass through, so the D52 line about every agent edit becoming a Mozaic event holds only for agents that use them.
- **D111 (slice 2):** **A diff shows in its tool row, unified by default, with split as a setting.** The row's title carries `+N −M`; an edit waiting for approval opens to its diff with the approval bar under it; code keeps syntax colors by file type, and the unchanged lines between hunks fold to "⋯ N unchanged lines". `diff-view = "split"` under `[extensions."dev.mozaic.agent"]` puts old and new side by side.
- **D114 (slice 2):** **A terminal's earlier Claude session comes back as soon as the terminal is open in a window.** The window sends `resume-wanted` when it shows a terminal whose session the log still has open, and again when the agent restarts. The agent resumes it (D113, ADR 0021). A terminal you never used `@` in costs nothing, and one that isn't in a window waits until it's shown or until you type `@`.
- **D121 (slice 3):** **Claude's answers open files in three ways, each its own setting:** a Markdown link to a local file, a path written as code (`src/app.rs:48`, read from the turn's folder, with the editor going to that line), and the file names on a tool row. All three are on by default. `[extensions."dev.mozaic.agent".open-files]` switches `markdown-links`, `code-paths`, and `tool-files`. A file opens beside the terminal, as `mozaic open` does (D120).
  - **Settled when built:** code counts as a path when it has no spaces and has a slash, a `~`, or a file extension, the same test that already kept paths out of syntax coloring. `~/` means your home, and a URL never opens. A file opened to a line opens in the editor, Markdown too. Clicking a name on a tool row opens the file without expanding the row. A path to a missing file says it couldn't read it and opens nothing. With a switch off, the text reads as before, and a local link does nothing, since the window never navigates away.
  - **A file already open in the workspace is gone to, not opened again** (2026-11-10). ⌘-click opens a second panel. This holds for links in docs and for `mozaic open` too, which has no ⌘ and always goes to the open one.
    - With several open, it picks the one you're looking at, then one open as a tab, then the newest.
    - In tabs, its tab becomes active. On the canvas it's focused, and brought into view if any of it is outside: centered when it fits, its top-left corner shown when it doesn't.
    - Going to a line switches a Markdown file in Read to Edit.
    - **Settled when built:** a file panel's editor now takes the keyboard whenever its panel is focused. Before, it did only when first made, so going to an open file left the keyboard nowhere.
- **D123 (slice 3):** **A panel belongs to a terminal, and what you tell Claude about it goes to that terminal's current Claude session.**
  - A file opened beside a terminal (from Claude's answer, or with `mozaic open`) links to that terminal. One opened from a linked doc's link inherits the doc's terminal. The pool keeps the links (`mozaic:workspace` 0.4.0, `link-panel` and the `links` query), and only a terminal can be linked to.
  - After a `clear`, feedback reaches the terminal's new session, and with no session running, the prompt starts one.
  - The agent opening panels itself waits for the MCP server (D40).
- **D124 (slice 3):** **Where it goes is always shown, with ▾ to change it.** The default is the terminal the panel is linked to, then a terminal in its group (D122), then the last terminal you asked Claude from, then the workspace's first. Picking another terminal re-links the panel.
- **D125 (slice 3):** **Feedback is typed on the panel, or collected for a bigger ask.** Selecting text in a file panel, editor or rendered doc, shows a bar like the mock's:
  - **Tell Claude…** opens a one-line box at the bottom of the panel. Enter sends your words with the selection.
  - **Add to work's prompt** puts the selection as a chip in that terminal's Claude prompt, and you stay where you are. A chip can be removed with ×.
  - **Ask about this** sends "What does this mean?" with the selection.
  - **@** in a file panel's header opens the same box for the whole file.
  - Prompts carry **excerpts** (`mozaic:agent` 0.8.0): the path, the line range when the editor knows it, and the selected text in the content store. The agent puts them after your words, each as "From `path`, lines 3–5:" and the text in a fence it can't close, or "I'm looking at `path`." for a whole file. The turn notes "showed the agent: lines 3–5 of app.rs". Older prompts and turns upcast to none.
  - **Settled when built:** a prompt with excerpts never steers a running turn; it waits its turn, as a piped command does. Chips live in the window, so a reload drops them. A selection in a rendered doc has no line numbers.
  - **Not yet:** selections in terminal blocks and Claude's answers, and the agent opening panels (D40).
- **D126 (slice 3):** **Right-clicking selected text gives a native macOS menu: Cut, Copy, Paste, Select All, and an Agent submenu.** The submenu has Prompt…, Add as context, and Ask about this, then the workspace's terminals under "Send to", the current one checked, where picking one re-links the panel (D124).
  - The window describes the menu, and the main process builds it with Electron's own roles, so cut, copy, and paste work as anywhere else on the Mac.
  - The Agent submenu appears on a selection in a file panel. Elsewhere, any selected or editable text gets the plain menu, and the canvas's own menus are unchanged.
  - **Replaced by D129:** Mozaic draws the menu itself.
- **D127 (slice 3):** **The panel's prompt box and selection bar are settings.** `[extensions."dev.mozaic.agent".panel-feedback]` takes `prompt-box`, `floating` by default or `footer`, and `selection-bar`, on by default.
  - The floating box opens where you were: over the selection, or under **@**. Esc, sending, or a click elsewhere closes it. "Sent to work" shows as a small note in the panel's corner.
  - A third value, `sidebar`, puts the box in the right sidebar's Ask Claude section (D128).
  - **Since D129,** `sidebar` is the default and the selection bar is off by default.
- **D129 (slice 3):** **Mozaic draws the right-click menu, and the agent's actions go to the sidebar.**
  - The menu has D126's items: Cut, Copy, Paste, Select All, and on a file selection Agent ▸ Prompt…, Add as context, Ask about this, and Send to. Cut, Copy, Paste, and Select All still run Electron's own commands (`webContents.cut()` and the rest), so they act on the selection as before. It never takes focus from the text, and arrow keys, Enter, and Esc work while it's open.
  - With `prompt-box = "sidebar"`, now the default, all three actions open the sidebar. Prompt… adds the excerpt and puts the cursor in the sidebar's field, Add as context adds it, and Ask about this sends the question and says so there. **@** in a file's header works like Prompt….
  - **The sidebar's Ask Claude section is a composer for one terminal.** ▾ picks the terminal, each excerpt shows as a card with its text and ×, and Send sends the field with every excerpt. The excerpts are that terminal's prompt chips, so they show in its own prompt too, and picking another terminal carries them over.
  - `selection-bar` is now off by default. The floating box and the footer stay as settings.
  - **Since D132,** the Agent submenu is Prompt… and Copy as context.
- **D132 (slice 3):** **The Agent submenu is Prompt… and Copy as context.** Add as context, Ask about this, and Send to leave the menu. The selection bar still has them when it's on, and the composer's ▾ still picks the terminal.
  - **Copy as context** copies the selection's text and remembers which file and lines it came from. Pasting that same text into a Claude prompt, the terminal's @ Claude field or the sidebar's composer, adds it as that terminal's context, a card or chip naming the lines, instead of the text. It keeps working for every paste until you copy something else. A paste anywhere else is plain text.
  - **Settled when built:** the window remembers the copy, so it doesn't last through a reload. A whole-file excerpt copies its path.
  - **After Send, the composer's note offers Show terminal and Open as tab** for the terminal Claude answers in, and stays until it's dismissed or replaced. Show terminal focuses it on the canvas, or opens it as a tab when the canvas isn't showing.
- **D148 (2026-11-13):** **Claude runs inside a terminal's container when the terminal runs in Docker (D147),** so its commands run there too.
  - **The agent stays generic:** for a provider whose entry sits in `node_modules`, it installs that same package at the provider's adapter version into a shared Docker volume, `mozaic-agents` at `/opt/mozaic`, from a throwaway `node:22-slim` container, then starts it with `docker exec -i` and the volume's own `node`. Any Debian- or Ubuntu-based image works, with no Node of its own. The install runs before the start deadline, so a first install's download doesn't count against it.
  - **Signing in happens once, inside a container** (chosen over a `claude setup-token` token kept in the keychain). Every Mozaic container keeps Claude's config in the volume (`CLAUDE_CONFIG_DIR=/opt/mozaic/claude`), and `claude` is on its PATH, linked from the Linux binary the adapter's SDK ships. Signing in from any container signs in all of them. Until then, a turn stops with "Authentication required" and a line saying to run `claude` there and sign in.
  - **Your Mac's login is never copied in:** a container refreshing it could sign your Mac's Claude out.
  - Containers set `IS_SANDBOX=1`, so Bypass permissions works as root there; it stays off until picked in the session bar.
  - Settings → Agent → Inside containers turns it off. Mozaic's MCP tools aren't passed to a container session yet, and a session doesn't resume across the Mac and a container, since each keeps its own transcripts.
- **D74:** **Agent features come from what the agent advertises over ACP, rendered generically,** not recreated from Claude Code's UI. Which ones Mozaic builds is decided one by one (the backlog's "Agent features to evaluate"), not taken wholesale.

## Consequences
- Agents are generic from day one. Claude is one registry entry among many.
- ACP v2 (draft since July 2026) will change diffs and message patching. The Rust SDK's version negotiation and `mozaic:agent` absorb that.
- Claude features ACP can't express only exist if the adapter exposes them through `_meta`.
- ~~Spike question: whether the Rust ACP SDK runs inside the WASM agent extension.~~ Answered by P2: it does, unmodified.
- **P2 found that `claude-agent-acp` never calls `terminal/*`.** Claude Code runs its own Bash and reports output through `_meta.terminal_output`, so D51 was revised: render plus a context note, configurable.
- Before M6 (Shareable), check whether the SDK's terms allow claude.ai login in a shared app, or whether users need an API key.
- **D96 needs `node` and `npm` on the login shell's PATH.** The adapter can trail the newest release: on 2026-11-09, Claude 2.1.308 matched adapter 0.94.0 while 0.101.1 was out, so adapter fixes arrive when you update Claude.
- Running your own Claude is outside what the adapter supports fully. Its maintainer: "We can only support custom claude executables so much" (claude-agent-acp #498).
- Found while testing D96: since 0.101.0 the adapter starts sessions in `auto` mode when your settings name no `defaultMode`, so Claude runs commands without asking, and it doesn't check that your Claude accepts `auto`. Mozaic's default mode is still to decide.

## Options considered
- **Our own protocol, ACP bridge later** (briefly accepted as D52): our own Claude sidecar on the Agent SDK. Only Anthropic dependencies under Claude, but every generic feature ACP already has (permissions, elicitation, client terminals, fs, session list/resume, the registry) would have to be reinvented.
- **CLI stream-json from Rust:** no extra runtime, but interrupts and mode switches go through the SDK's undocumented control protocol.
- **TUI + hooks + transcripts:** the ccx approach. Highest churn, no rich UI. A raw TUI is still available by typing `claude` in any shell.

## Feedback log
- **2026-11-13: D148, Claude inside containers.** After projects in Docker were scoped without it, Autumn moved it into the MVP:
  > "yeah, I fear I want claude in docker to be in MVP"

  Two ways to sign in were offered: once inside a container (recommended), or a long-lived token from `claude setup-token` that Mozaic keeps in the keychain. Autumn chose signing in inside:
  > "a"
  - Checked by hand: the adapter answers `initialize` and opens a session inside the container, reports "Not logged in", and offers Bypass permissions; a prompt then fails with "Authentication required".
  - The container recipe (the volume, the sign-in folder, the `claude` link) sits in `shell/docker/enter.sh` for now; it belongs with the provider (D138) once a second provider runs in containers.
- **M1 interview, 2026-11-03.** Neutral core plus Claude extras chosen.
- **M1 interview, 2026-11-03.** Synced separate Bash chosen; the PTY tool may never happen.
- **M1 interview, 2026-11-03.** Own protocol with a later ACP bridge chosen after weighing dependency risk:
  > "lets also talk about the risk of having a dependency here"
- **M1 interview, 2026-11-03.** D52 revised to ACP from day one after researching ACP's state: stable v1, 1.0 Rust and TS SDKs, JetBrains co-maintaining, a registry with dozens of agents.
  > "I want things to be generic when possible"

  On the adapter:
  > "i dont know if i want claude-agent-acp to be forked at all"
- **M1 interview, 2026-11-03.** No fallback adapter:
  > "we are never writing our own agent or SDK."
- **M2 spike, 2026-11-03.** D51 revised after P2: the session starts in the shell's cwd, and later moves reach the agent as a context note on the next `@`.
  > "This should probably be in a system setting TBH, but lets default to 1 for now"
- **M2 feel test, 2026-11-03: a turn in progress survives a reload.**
  > "restarting does weird stuff"
  - After a window reload, a running Claude turn lost its block and its pending ask showed as a loose card. On attach, the daemon now also sends each in-progress turn (its parts, tools, prompt, and cwd) before the pending asks, so the block and its inline ask come back. A daemon restart still ends the turn (no agent resume yet).
- **M2 feel test, 2026-11-03: D74 accepted.**
  > "it should come generically from the ACP, but I would like to evaluate what features we implement for this."
- **M3 planning, 2026-11-03: agent features evaluated** (backlog table).
  - **In M3:** one picker for modes and model/effort/fast (D108), ⌘. stops a turn (D107), file edits as diffs, the context meter, and restore-only resume (each stream's session comes back after a restart, D64; built as D113 and D114).
  - **Later:** the `/` menu (`@ /name` still reaches the agent as text), plan view, and hook output.
- **Slice 2, 2026-11-06: D91, when a terminal's agent session starts.** The plan said in the background when a terminal opens (A4.2). Probe P9 measured a session at about 750 MB. Three options were offered, and Autumn chose starting when you type `@`:
  - **Chosen over when the terminal opens,** where the first `@` never waits, but every open terminal costs about 750 MB whether you use Claude there or not.
  - **Chosen over on a terminal's first `@`,** which costs memory only where you use Claude, but makes that first `@` wait about 1 s (P9) to 2.5 s (P2).
- **Slice 2, 2026-11-06: D92, one adapter per terminal session.** `claude-agent-acp` can hold many sessions and close them one at a time. Two options were offered. Autumn asked what cmux does: it runs each Claude as its own `claude` process, learns what it's doing through Claude Code hooks reporting to cmux's socket, and was running 13 of them at about 478 MB each. Autumn chose cmux's isolation:
  - **Chosen over one shared adapter for all terminals,** which saves 130 MB per extra session, but one adapter crash or hang would end every terminal's conversation at once.
- **Slice 2, 2026-11-09: D95, how much of a turn is logged.** Each logged event costs about 3.3 ms of drive flush (ADR 0019), and a long answer is about 1,000 pieces (P2's pieces averaged 13 characters). Three options were offered: log every piece, batch text every 200 ms and at boundaries, or log only boundaries with live text unlogged. Autumn asked:
  > "any way of streaming the text and still logging it at the same time?"

  Two more were offered, and Autumn chose live pieces plus batched logging:
  - **Chosen over logging every piece without a flush each,** where the next flushed event secures the earlier ones: one path and every piece kept, but about 400 events per answer forever (D47 never rewrites), and each piece reruns the window's watch and resends the whole turn.
  - **Chosen over logging every piece with a flush,** the simplest mirror of ACP, but about 3 s of the reactor host's time per long answer.
  - **Chosen over batching alone,** one path and lean, but text arrives in 200 ms bursts.
  - **Chosen over boundaries only with live text unlogged,** which streams and logs least, but a restart mid-turn loses the partial answer (against A4.3).
- **Slice 2, 2026-11-09: D96, where Claude comes from.** The adapter pins the Agent SDK, which bundles its own Claude Code (368 MB installed). Four options were offered: the adapter with its bundled Claude (recommended), the adapter running your own `claude`, npx at session start, or a command you install and name in settings. Autumn said:
  > "I really dont like this adapter stuff. I want to keep claude up to date, but I also want these integrations to happen."

  A second set was offered, recommending that Mozaic auto-update the adapter together with its bundled Claude. Autumn leaned to their own `claude` and asked how mismatches fail:
  > "honestly b is ideal here. lets weight the cons here tho. how many mismatches does claude have in the past?"

  A test ran 19 adapter and Claude pairs against a fake Anthropic API (a file read, and a Bash permission ask that was rejected). Claude 1 week to 7.5 months newer than the adapter worked in every pair, and 6.5 months older worked. 8 months older was refused at start (`--permission-mode auto`), and 11 months older hung creating the session. The issue history (about 13 incidents in 14 months) agreed. Three options were offered, and Autumn chose keeping the adapter at or behind their Claude:
  - **Chosen over the newest adapter with a warning when your Claude is behind,** which gets adapter fixes first, but sits on the side most breakage came from.
  - **Chosen over a pinned adapter updated by hand on a notice,** where nothing changes without you, but whether Claude is ahead or behind depends on timing.
  - **Chosen over Mozaic updating the adapter with its bundled Claude,** where the pair is always the one released together, but Mozaic's Claude is a second install that can differ from your terminal's.
  - **Chosen over speaking Claude's stream-json directly,** with no adapter at all, but Mozaic would take over the adapter's job (against D52).
- **Slice 2, 2026-11-09: D97, how the agent learns how to start a provider.** With D96 the command depends on your Claude's version, and a reactor can't send another reactor a request yet. Three options were offered, and Autumn chose a logged fact:
  - **Chosen over requests between reactors,** direct and typed, but it needs new host plumbing, two reactors waiting on each other can deadlock, and nothing records which command ran.
  - **Chosen over each provider running its own ACP client from a shared crate,** with no coordination at all, but "agent" becomes a library and each registry agent needs its own extension (against D52).
  - The options named the fact `claude:provider-ready`. It was recorded as a `mozaic:agent` fact that providers log, since the agent would otherwise have to name every provider.
- **Slice 2, 2026-11-09: D99, the mode a session starts in.** Your Claude settings name no `defaultMode`, and testing D96 showed adapters before 0.101.0 start in `default` and later ones in `auto`. Three options were offered, and Autumn chose starting like the terminal:
  - **Chosen over always starting in `default`,** where you see every command and edit first, but it asks far more than your terminal does.
  - **Chosen over leaving it to the adapter,** with no code, but the mode changes when a Claude update pulls in a newer adapter.
- **Slice 2, 2026-11-09: D100, an `@` sent mid-turn.** The adapter offers both `_session/steering` (since about 0.73) and a second `session/prompt` that waits. Four options were offered, and Autumn chose steering:
  - **Chosen over queueing as the next turn,** plain ACP for every agent, but a correction waits until Claude has finished.
  - **Chosen over cancelling the running turn,** the simplest model, but it throws away work, and Esc already cancels.
  - **Chosen over refusing while busy,** with nothing to track, but you wait or retype.
- **Slice 2, 2026-11-09: D104, how a piped command's output reaches the agent.** Reactors could write content but not read it. Three options were offered, and Autumn chose a content reference with a new `read-content` import:
  - **Chosen over inline text in the prompt request,** the smallest change, but the output would sit in the log forever, past block retention and past a clear.
  - **Chosen over pointing at the block itself,** which stores nothing new, but the agent would have to know the terminal's page format.
- **Slice 2, 2026-11-09: D105, how much output a pipe sends.** Three options were offered, and Autumn chose the start and the end, capped by size:
  - **Chosen over the last 2,000 lines,** simpler, but it loses the first error, and one huge line gets past a line count.
  - **Chosen over no cap,** where Claude sees everything, but one noisy build can fill most of a session's context.
- **Slice 2, 2026-11-09: D107, the key that stops a turn.** The plan said Esc, but Esc belongs to the shell and its programs while Claude works. Three options were offered, and Autumn chose ⌘. with a Stop button:
  - **Chosen over Esc while a turn runs,** which matches Claude Code, but takes Esc Esc and Esc chords from zsh, and can't stop a turn while vim is open.
  - **Chosen over ⌃C at an empty prompt,** the universal stop, but Mozaic would have to know the line is empty, and a late ⌃C meant for a command could cancel Claude instead.
- **Slice 2, 2026-11-09: D108, where the agent's options live.** The adapter offers Mode, Model, Effort, and Fast as ACP config options, so the data side was settled as a generic mirror. Three placements were offered, and Autumn chose a session bar above the prompt:
  - **Chosen over one title bar button,** which takes no stream space, but is far from the prompt and ambiguous once a window holds several terminals.
  - **Chosen over a chip on each turn,** which records what each turn ran with, but can't be set before the first turn and scrolls away.
- **Slice 2, 2026-11-09: the session bar and the prompt in one card.**
  > "any way of building both into a ssingle card? the visual is a litle off for my taste"
  - The bar sat on its own line with a rule above the prompt. Both now sit in one `--surface` card like the turn cards, with the option labels lined up with the prompt's text.
- **Slice 2, 2026-11-09: menu descriptions take one line.**
  > "this has too much text" (the Agent menu, where each subagent's description ran four or five lines)
  - Each description is cut to one line with "…", and the full text shows on hover and stays readable to screen readers.
- **Slice 2, 2026-11-09: D109, what the context meter shows.** Three options were offered, and Autumn chose a small bar with token counts and the cost on hover:
  > "b. again, all of these options I imagine are tunable. As in, we can set in settings if we want any / all of these showing or not"

  > "again, each of the other agent toggles I want to be tuneable as well."

  > "keep in mind there might be other options that I want to show up in that bottom bar"
  - **Chosen over "82% left" alone,** Claude Code's wording and the smallest, but with no sense of scale on a 1M window.
  - **Chosen over counts and cost inline,** everything visible, but on a subscription the dollar figure reads like a bill.
  - Both of the others are available as settings, and so is hiding any option in the bar.
- **Slice 2, 2026-11-09: D110, where an edit's exact diff comes from.** Two options were offered first: ACP's standard diffs only, or asking Claude's adapter for exact git patches through its `diffPatch` extension. Autumn chose the patches. Building it showed that advertising `diffPatch` switches the adapter into its JetBrains AIR mode for every tool: Read results stopped arriving and updates dropped their inputs. That changed the option's cost, so it went back to Autumn with three options, and Autumn chose Mozaic's own preview:
  - **Chosen over becoming an AIR client,** which gets exact patches from the adapter, but takes on JetBrains' reporting variant for every tool.
  - **Chosen over standard diffs only,** with no preview work, but only the replaced snippet, without line numbers, at the moment you approve.
- **Slice 2, 2026-11-09: D111, how a diff looks.** Three options were offered (unified, split, or unified with split as a setting), and Autumn chose the setting.
  - **Chosen over unified only,** compact, but harder to compare a rewritten block.
  - **Chosen over split only,** easy to compare, but it needs width a terminal pane may not have.
- **Slice 2, 2026-11-10: D114, when a terminal's earlier session comes back.** Autumn asked why a terminal didn't just load its Claude session. D91 starts sessions on `@` because each costs about 750 MB. Three options were offered, and Autumn chose bringing it back as soon as the terminal is open in a window:
  > "for your first question, I want b"
  - **Chosen over waiting for `@`,** as D91 does, which costs nothing for terminals you don't talk to Claude in again, but the first `@` after a reload or restart waits a second or two.
  - **Chosen over every terminal that had a session, right after a reload or restart,** which has everything ready, but starts an adapter for each one at once, including terminals in no window.
- **Slice 3, 2026-11-10: D121, opening files from Claude's answers.** Autumn asked "do links in claude output also open the file?" They didn't yet. Three options were offered, each including the one before: Markdown links to local files, then paths written as code, then the file names on tool rows. Autumn chose all three, each switchable:
  > "just make all of these toggles"
  - Building it showed that a file already open got a second panel. Asked whether to go to the open one instead, Autumn said yes, with ⌘-click for a second:
    > "yes, with an option to command-click to open a seconf panel"
- **Slice 3, 2026-11-10: D123–D125, panels that belong to an agent.**
  > "when possible, I want panels to be associated to agent instances. if a file is open from the agent, or an agent opens some kind of panel, or a panel is in a group with an agent, I would love to have added features where I can prompt claude feedback, etc. on the panel, and it just automatically goes to that instance. this is work with the mozaic MCP though"
  - The MCP server (D40) is out of M3, so three options were offered: build the part that needs no MCP now, pull the MCP server in first, or wait. Autumn chose the part without it ("a").
  - **D123:** Autumn chose linking to the terminal, so feedback reaches its current session ("a"), over the exact session, whose links break on every `clear`.
  - **D124:** Autumn chose a bar that names its target with ▾ ("a"), over a fixed rule with no picker, or asking each time.
  - **D125:** the mock's bar adds a selection to the agent's prompt or asks a canned question, and Autumn's request was to prompt on the panel. Autumn chose both ("c"), over the panel box alone ("a") or the mock alone ("b").
- **Slice 3 feel test, 2026-11-10: D126 and D127, a right-click menu and a smaller box.**
  > "I imagine that highlighting text, and right clicking gives me a bunch of actions. Among those actions are the typical copy/paste/cut, etc., but I want one that's just "agent". in the submenu, there's "prompt" or "add as context", and then there's the different agents its choosing from yada yada. Also, I want this GIANT footer bar to just be something that shows up either on the right side railing or in the front or what have you. I imagine that pop outs like these would be better served as settings. In general: settings settings settings! tuning tuning tunign!"
  - The menu is native rather than drawn by the window, so the clipboard items behave exactly as the Mac's do.
  - The footer became one of two settings for the box, with the floating box as the default, and the selection bar got its own switch.
- **Slice 3 feel test, 2026-11-11: D129, Mozaic's own menu, and everything to the sidebar.**
  > "I dont want this to show up when highlighting, I only want this side bar. can it be Mozaic native btw? I dont want the macos pop up menu to show if I can avoid it. Also I want ALL of these options to open the side bar for claude"
  - "This" was the selection bar, "this side bar" the right-click menu, and "these options" Prompt…, Add as context, and Ask about this.
  - Read "Mozaic native" as drawn by Mozaic instead of macOS. The clipboard items still go through Electron, so only the drawing changed.
  - The bar's absence and the sidebar became the defaults, rather than settings Autumn would have to set, since they're what Autumn uses.
- **Slice 3 feel test, 2026-11-11: D132, two items in the Agent submenu.**
  > "I just want "prompt" and "copy as context" for the agent submenu btw. the "copy as context" means than any time I paste something in a claude terminal, the specific file or selected text is put in the context. this is for alter"
  - Read "a claude terminal" as the places a prompt to Claude is typed, the @ Claude field and the sidebar's composer, so pasting into a shell still pastes text. Read "this is for alter" as "for later": the copy waits until you paste it.
- **Slice 3 feel test, 2026-11-11: where an answer went.**
  > "when I send something here, I get a notification that it was sent. maybe give me some options to open the tab where the agent is running?"
  - Two buttons rather than one, since the canvas and a tab are both ways to watch the answer. The note no longer fades while it has them.
- **Slice 3 feel test, 2026-11-11: a submenu off the bottom of the screen.**
  > "the submenu always opens down. if I right click far enough toward the bottom of the screen, its not popping up, which makes it impossible to click the options"
  - The test window couldn't reproduce it: the submenu already moved up to stay inside the window. The likely cause was a window that reaches behind the Dock, where "inside the window" can still be hidden. The menu and its submenu now keep to the part of the window the screen shows (the screen's available area, which leaves out the Dock and the menu bar).
