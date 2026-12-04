# Backlog

Ideas that are wanted but not designed yet. Each one links to where it came up.

## Source control, in a way that feels intuitive
> "For the future: we'll have to figure out how to include source control in this. In a way that feels intuitive." (mock comment, 2026-11-02)

Starting thoughts, none chosen yet:
- Git shows up in three places today: the rich `git status` block, "Commit + push" from Claude, and worktree slots in the stack sidebar. Tie them to the **workspace** rather than to any one panel.
- **Title bar:** a branch chip next to the workspace name (`1201-open-a-checks-run · 4 changed · ↑1`). Clicking it opens changed files, stage/commit, and a branch/worktree switcher.
- **Per panel:** a small branch tag on any session working in a different worktree, so drift is visible.
- **Rail:** a dot on workspaces with uncommitted or unpushed work, like the existing "needs attention" marks.
- **First version built (2026-11-12), following the mock:** git sits on each terminal, not the workspace. A ⎇ chip under the input shows the branch, ahead and behind, and the changed count, and its menu switches branches or makes a new one. Built as the `mozaic:git` extension (D67, ADR 0024).
- **Follow-ups:** the changed files with diffs, staging and a commit box; watching `.git` so changes made elsewhere show at once; pull, push, and worktrees.
- **Not tied to the workspace** (2026-11-12):
  > "source control is SUPER important, but I dont like the proposal you gave it. Seems much more complicated since workspaces arent necessarily always tied to a folder"
  - A workspace can hold terminals and files from several repos, or none, so the starting thoughts above don't hold. A new proposal is due when this comes up in the order (`next-steps.md`, step 6).

## Colors (decided 2026-11-03: Latte / Frappé; see ADR 0008)
Parked. See ADR 0008.

## Terminals × agents fine-tuning
See ADR 0012:
- Chapters: break rules, header summary, what auto-expands
- piping a selection within a block
- default set of One stream layers

## Mozaic as an MCP server for its agents

> "I like the idea of the context meter. this is a MASSIVE architectural question (FOR THE FUTURE), but it would be cool to have the backend be an MCP where the agent in here can make calls to get additional information about the panels, IDE, etc."

- Each workspace exposes tools such as `list_panels`, `read_block(id)`, `get_pinned`, `get_stack_status`, `open_in_ide(path, line)` and `get_git_status`. The agent pulls what it needs instead of getting the whole stream pushed into its prompt.
- The context meter becomes a ledger of what the agent pulled, and you can drop any item.
- Scope follows the workspace: its own panels, shared panels, and whatever you include.
- Reads are silent. Writes (run, edit, restart a service) show up as a block you approve.
- Open questions: push vs. pull, and whether agents outside Mozaic (your own Claude Code) connect to the same server. Belongs on the architecture agenda.
- **First version built 2026-11-13 (D146):** `mozaic mcp`, which the agent passes to each Claude session, with `list_panels`, `recent_commands`, `command_output`, `open_file`, and `git_status`. Follow-ups:
  - Reads are silent: built 2026-11-13 as Settings → Agent → Quiet reads, off by default (D149).
  - Extensions offering tools: built 2026-11-13, by naming WIT queries and requests in `mozaic.toml` (D149). Per-slot tools need runtime registration (D58).
  - Writes as a block you approve (run, edit, restart a service).
  - `get_pinned`, `get_stack_status`, and opening a file at a line.
  - The context meter as a ledger of what Claude pulled.
  - Your own Claude Code connecting from a Mozaic terminal (`claude mcp add mozaic -- mozaic mcp`), untested.
- **Panels that belong to an agent** (2026-11-10):
  > "when possible, I want panels to be associated to agent instances. if a file is open from the agent, or an agent opens some kind of panel, or a panel is in a group with an agent, I would love to have added features where I can prompt claude feedback, etc. on the panel, and it just automatically goes to that instance. this is work with the mozaic MCP though"
  - A panel links to a terminal's Claude session when it was opened from that session's answer (D121), when the agent opened it, or when it shares a group with that terminal (D122).
  - Feedback typed on a linked panel, about the file or a selection in it, goes to that session as a prompt with the panel attached.
  - The agent opening panels itself needed the MCP server (D40); `open_file` does it since D146. The rest was built without it (D123–D125, 2026-11-10).

## Tunable visibility for block actions

> "some actions I think should be like - Always show - Show when uncompact etc. Not quite sure how this all would look"

- Each block action, core or from an extension, gets a visibility level: **Always** (even in Compact), **Detailed only**, **Hover**, or **Menu only** (⋮ and right-click).
- Extensions set defaults (git: Stage all on Hover, Revert hunk in Menu only); you override per action.
- Likely tuned right where you notice it: right-click an item in the ⋮ menu → Show: Always / Detailed / Hover / Menu. A settings list can come later.

## Where a terminal runs (VM / host switch)

> "another extension: probably some kind of VM logic here. would probably be a switch between the path. that is an extension that I am NOT touching though"

- Parked, and not something to build. The only core requirement: the path segment of the prompt line is an extension slot, like the branch selector, so a host/VM/container switcher could sit there and the backend would route the PTY.
- **Containers should be big** (2026-11-10):
  > "also big side note: would love docker containers or apple containers to be big here as well"
  - This moves the entry from parked to wanted, with Docker and Apple's `container` named. Possible shape: a terminal that runs inside a container, container panels (status, logs), and containers that belong to a workspace. Not designed yet.
- **First version built 2026-11-13 (D147):** a project folder runs in Docker, switched by a chip under the input. Follow-ups:
  - Claude inside the container: built 2026-11-13 (D148). Left: saying "sign in" before the first prompt, from the adapter's auth status; the container recipe moving to the provider; Mozaic's MCP tools inside.
  - Apple's `container` as a second runtime.
  - Port chips for a container's published ports, and `mozaic open` and the MCP tools from inside.
  - Stopping a container when its last terminal closes, as a setting.
  - The "Shell restarted" line saying where the new shell runs.
  - Compose devcontainers, and devcontainer features and lifecycle commands (`postCreateCommand`).
  - A Choose… button for the Folders list.
  - The warm spare shell restarting when its folder moves between This Mac and Docker; today a spare started in Docker stays there until it's used.
  - `mozaic http` inside containers.
- **Other machines over SSH** (2026-11-13, from comparing Mozaic with Herdr, herdr.dev): Herdr's core runs terminals on any machine you add over SSH or Tailscale, and they show in the same sidebar as this Mac's. Starting thoughts, none chosen yet:
  - The prompt line's host segment (D171) shows and switches a terminal's machine, as it does for This Mac and Docker.
  - The PTY holder (D63) already speaks a small framed protocol over a Unix socket, so a holder on the other machine, reached through a socket SSH forwards, is the natural seam.
  - Open: shell integration needs Mozaic's `ZDOTDIR` on that machine (D66), and process observation (ports, the live folder) uses macOS's kqueue and libproc (D65), so it needs another source there.
  - **When:** after Release 1.

## Settings for baked-in stream behaviors

> "lets bake this in. for the future: this again, will be a toggleable setting"

- Flag lens is on by default; later it becomes a setting you can turn off. The same likely applies to other baked-in behaviors (path previews, auto-chapters, thread digest).

## Skills, not a separate "recipe" concept

> "the problem with 'recipes' is that I could imagine someone wanting to do a lot more fine-tuning here. If there isn't a way to have claude skills as well, what's the point?"

- Saving a chapter writes a normal Claude skill (`~/.claude/skills/<name>/SKILL.md`). The save dialog is a friendly editor for it; the file is where fine-tuning happens.
- The / menu is your skills library: existing skills plus ones saved from chapters. Claude can also pick a skill up on its own when you ask in plain words.

## Optional integrations between extensions
> "some future feature: perhaps extensions come with optional integrations if certain extensions exist? I could imagine that the scratch extension doesn't necessarily need to depend on terminal or agent" (slice 3, 2026-11-11)

- **Today:** an extension that names another package's facts in its WIT can't load without that package. `mozaic:scratch` hears the terminal's `block-started` and the agent's `turn-started` to record runs, so it refuses to load if either is missing.
- **Starting thoughts, none chosen yet:**
  - A `reacts` entry could be marked optional, so the daemon loads the extension without it and simply never delivers those facts.
  - Or an extension's integrations could live in small add-on packages that load only when both sides are installed, the way VS Code extensions activate on another extension.
  - Either way, the extension builder's Installed list (D137) could show which integrations are active.

## A file explorer panel
> "side note for when we're adding more panel types: would love one for a file explorer" (slice 3, 2026-11-11)

- **Where it goes (D138):** the file extension already owns files, so the explorer is a second panel type from it, not a new extension. Opening a file from the tree uses the file panel and its `new-panel` setting (D131).
- **First version built (2026-11-12): a Files sidebar app,** on the left rail. It shows a tree of the folder of the terminal in front of you, or picks among the workspace's terminals' folders from a dropdown, and clicking a file opens it beside that terminal through the file extension's `open` request, as `mozaic open` does. The daemon lists a folder for the window (`list-folder`, folders first, `.git` and `.DS_Store` left out) rather than through an extension request, so browsing writes nothing to the log.
- **Follow-ups:** the tree doesn't update when files change; a panel version; hidden names as a setting; the file extension can't read a file reached through a link out of the folders it may read (found with a linked `.zshrc`).
- **Starting thoughts, before the first version:**
  - A tree rooted at a folder, defaulting to the folder of the terminal it was opened from.
  - Live updates through the same file watching the file panel uses (D89).
  - It could also be a sidebar app instead of, or as well as, a panel.

## Claude's plan in the sidebar
> "meh, later" (slice 3, walking through the mock's sidebar apps, 2026-11-11)

The mock's plan.md app: the to-do list Claude works through, with finished steps checked off, for each terminal in the workspace where Claude is working. Claude already sends its to-do list as it works; the agent extension would keep it, and the app would show it.

## A settings screen like VS Code's
> "will there be a feature soon for a settings menu? I imagine it being pretty involved, would love for it to feel sort of similar to vs code. add this to the backlog if not" (slice 3, 2026-11-11)

- **What it builds on:** every extension already declares its settings as a WIT record with defaults in `mozaic.toml` (D106), the window watches each extension's settings, and the daemon saves one setting at a time while keeping your comments (D83's `save-setting`). Panel types… and Tab tiling are small versions of it.
- **First version built (2026-11-12):** ⌘, or Settings… in the palette opens one searchable dialog of every installed extension's settings, drawn from their WIT: On/Off for a bool, buttons for an enum's choices, a field for a number or text. A dot marks what you've changed from the default, and Reset takes it back out of `settings.toml`. The daemon describes each extension's settings and defaults (`list-settings`).
- **Second version (2026-11-12),** from Autumn's "I want separated tabs, and I want this to feel more compact with different sections. I want decriptions" and "I need more input types. one for timing, one for file picking, dropdowns, etc.": a tab per extension, a section per group of settings, and a description under each setting from its WIT doc comment. Switches for on/off, dropdowns for choices (one shared dropdown whose menu floats above the dialog, which the session bar uses too), times typed like `1m 30s`, `%` and `px` beside numbers, Choose… for files and folders, and lists you add to and remove from. An extension marks a time, a path, or a unit by naming a type in its own WIT: `seconds`, `milliseconds`, `percent`, `pixels`, `file-path`, or `folder-path`.
- **One place for settings (2026-11-12):** "any kind of settings should exist in settings. the tiling options, panel configurations, etc." The Panel types…, Tab tiling…, and Rail buttons… dialogs are gone; those menu items open Settings at the right extension or search, and the rails are arranged in Canvas's tab.
- **Follow-ups:** choice names come from the WIT case, so Frappé reads "Frappe"; a button that opens `settings.toml`; the Choose… picker hasn't been tried by hand yet.
- **Starting thoughts, before the first version:**
  - One searchable page listing every setting from every installed extension, grouped by extension, with a control drawn from its type: a switch for a bool, choices for an enum, a field for a number or text, rows for a list.
  - A mark on each setting you've changed from its default, and a reset back to the default.
  - A way to open `settings.toml` itself, as VS Code opens its JSON, for comments and anything the page can't show.
  - Descriptions for each setting, which WIT doesn't carry yet; how an extension writes them is the first question to settle.

## Seeing what extensions can do and what to try

**Now Release 1 work:** the Extensions app (slices 1 and 6) and `[[feature]]` (slice 2) (`release-1.md`).
> "at some point: Im having trouble with having visibility into what extensions can do and what features there are that I can test. We should do something about this! add to backlog" (slice 5, 2026-11-12)

- **First version built (2026-11-12): What's new,** a sidebar app on the right rail listing Mozaic's features newest first, each with a line on how to try it, a dot on the ones you haven't marked seen, and the count on its rail button. The list is `app/src/renderer/features.ts`; each new feature adds an entry there.
- **Built in Release 1 (2026-11-16):** extensions declare their own features as `[[feature]]` in `mozaic.toml` (D170), What's new tags each with its extension and offers Show me (its app or its place in Settings), and the Extensions app has a page per extension.
- **Follow-ups:** an extension's page listing its features; Show me for a feature that lives in a panel or a menu, not an app or a setting.
- **What it builds on:** the Extension builder's Installed list already names each extension with counts of its facts, requests, queries, and settings (D137, D139). The command palette lists actions and sidebar apps (D141), and `mvp-m3.md` records what each slice built and how it was checked.
- **Starting thoughts, none chosen yet:**
  - Each installed extension gets a page of what it adds in words you'd use: its panels, sidebar apps, rail buttons, scratch kinds, settings, and the signals it raises, rather than counts of facts and requests.
  - A "new since you last looked" list of features with a line on how to try each one, such as "start a server in a terminal and look for its chip under the input". It could come from the progress notes each build already writes.
  - The palette could find features by name and say where they live, as well as run actions.
  - The settings screen above would show every setting with what it does.

## Web pages in the app
> "add to the backlog: in-app web page view and/or automated playwright browser" (2026-11-12)

- **What it builds on:** port chips already open `localhost:<port>` (D68), today in your default browser. Panels are a registry of kinds (D119), so a web page could be one more kind.
- **Starting thoughts, none chosen yet:**
  - A web page panel: a page beside the terminal that started its server, opened from a port chip or a link in an answer.
  - An automated browser, Playwright or Chrome's DevTools protocol, that Claude can drive and you can watch in that panel, for checking a UI change without leaving Mozaic.
  - The two could be one panel: a page you browse, which Claude can also drive.

## Settings for what's opinionated
> "more settings for the extensions please!! if its opinioniated, it should have settings! if they make sense of course" (2026-11-12)

- **First batch built (2026-11-12):** terminal `new-terminal-folder` (the folder of the terminal in front of you, by default, or home), `font-size` and `font`, `keep-open`, `show-ports`, `cursor` (block, bar, underline), and `announce-interrupted` (off: a command you stop with Ctrl-C or a port chip's Stop is no longer announced as a failure); agent `tool-calls` (last or all), `expand-edits`, and `quick-question`; canvas `workspace-view`; file `opens-as`, `wrap-lines`, `line-numbers`, and `close-brackets`.

- **Second batch built (2026-11-12):** agent `announce-after` (a Claude turn longer than this, 30 seconds by default, raises an `ok` signal when it finishes; a turn you stop isn't announced); terminal `quiet-commands` (`vim`, `less`, `ssh`, and the like never announce) and `option-as-meta`; canvas `panel-width` and `panel-height`; and the first settings for attention (`notify`: anything that needs you, only approvals, or nothing; `bounce-dock`), scratch (`warm-spare`), and workspace (`starts-with`: a terminal or nothing).

An inventory of fixed behaviors someone might want otherwise, by the extension that would own the setting; the ones above are built:
- **terminal:** new terminals open in `~` rather than the folder you're in; font family and size; the shell (`/bin/zsh -il`); Ctrl-C on a long command is announced as a failure; commands that never announce (`vim`, `ssh`, dev servers); Option as Meta; how many recent blocks stay open (3); scrollback (10,000 lines); `clear` starting a fresh session; the ports strip; cursor style.
- **agent:** announce when Claude finishes a turn; resume sessions right away or on the first prompt; `clear` ending Claude's session; show every tool call or only the last; edit diffs open or closed; the `@` trigger; the quick question ("What does this mean?"); how much piped output reaches Claude (10 KB + 40 KB).
- **canvas:** a workspace opening as canvas or list; the wheel over an unfocused panel; wheel to pan or zoom; dragging the background to pan or select; new panel size (720×460); opening several tabs switching to side by side.
- **file:** Markdown opening rendered or as source; wrap lines, close brackets, line numbers.
- **attention** (needs settings first): which signals notify and whether the Dock bounces; signals clearing once seen.
- **scratch** (needs settings first): the warm spare shell; how many recent scratches.
- **workspace** (needs settings first): a new workspace starting with a terminal or nothing.
- **window:** quitting leaving everything running; keyboard shortcuts; remembering the window's size.

## Themes you can change
> "also, I want theming to be able to change btw. again, add to backlog" (slice 3, 2026-11-11)

- **What it builds on:** D15 already says every token is themeable, by you and by extensions. The window's colors are CSS custom properties on `:root`, and Frappé is the only set today. The editor and code highlighting take their colors from their own rules beside those tokens.
- **First version built (2026-11-12):** the canvas extension's `theme` setting picks Frappé (the default), Latte, or System, which follows macOS light and dark. The window's colors, the terminal's ANSI colors, and syntax colors in answers and the editor all switch together. Pick it in Settings (⌘,).
- **Second version built (2026-11-16, Release 1):** themes come from extensions as `[[theme]]` (D170): a palette, 56 optional roles for each part of Mozaic, and the terminal's colors; canvas offers Frappé, Latte, Macchiato, and Mocha; ⌘P → Themes switches. Autumn: "I want MORE than the catppuccin token set".
- **Follow-ups:** your own theme without building anything: today a `[[theme]]` needs a whole extension with a WIT package and a built `folds.wasm`, so either a theme file in the config folder or extensions that are only `mozaic.toml` data, roles for what isn't wired yet (scrollbars, menu hover, sidebar headings, running blocks), and a theme picker in Settings rather than a text field.
- **Starting thoughts, before the first version:**
  - A theme is a named set of token values: the chrome, the terminal's ANSI colors, and syntax colors, so one choice changes every surface.
  - Latte and Frappé ship as the first two themes, and a setting picks one, with "follow the system" as a choice.
  - Your own theme is a file in the config folder that overrides any tokens you name and falls back to the base theme for the rest.
  - Extensions add themes the way they add sidebar apps, as data in their `mozaic.toml` (D138: theming is one shared extension point, not a theme per extension).
  - The settings screen above is where you'd pick one.

## An `AGENTS.md` for building extensions

**Now Release 1 work:** the author guide in slice 2 (`release-1.md`).

- **First version built (2026-11-16):** `docs/extensions/README.md` (rule one, the three flows, the layers: manifest and settings and apps, facts and folds, reactors; versions, testing, budgets) and `walkthrough.md` (branch-log: a setting, a request, a fact, a fold test, built and tested before it was written). Every Customize… copy and new extension's `AGENTS.md` ends by pointing to both. Still to cover: the process each extension follows (adversarial reviews, the isolated window), the decisions-as-defaults list in full, and the guide in the app (D152).

- **A reference generated from WIT** (2026-11-13, from comparing Mozaic with Herdr, herdr.dev): Herdr rewrites its agent guide and API types into the app's folder on every start, so they always match the installed version, and `--skill` prints them for an agent. Mozaic can generate the reference instead of writing it: every installed extension's facts, queries, requests, settings, and contributions, from its WIT and doc comments (D160, D167). Starting thoughts, none chosen yet:
  - A `mozaic guide` command that prints the author guide and that reference for an agent.
  - Customize… and `mozaic ext new` write the reference into the extension's `AGENTS.md`, in place of today's list of installed extensions.

- **Goal:** one guide that lets a person, or an agent, build a new Mozaic extension end to end.
- **First rule, before anything else (D138):** build on the extension that already owns the job. A new agent driver is a provider for the agent extension, not a new agent extension. What people want differently is a setting on the shared extension. A new extension is only for a job no extension owns yet.
- **What it covers:**
  - Each extension feature and what it does: facts, requests, queries, live updates, `reacts`, `logs`, settings, `put-content` and `read-content`, processes, timers, and `mozaic test`.
  - The decisions already made, built in as defaults, so a new extension follows them without asking. For example: WIT is the one schema language; settings layer as the default, then `mozaic.toml`, then `settings.toml`; output goes to the content store, never inline in the log; tests never approve agent permissions; real shells run in a throwaway `HOME`; recorded transcripts back replay tests.
- **The process each extension follows:**
  1. Build the feature.
  2. Run adversarial reviews of the design and the code.
  3. Test it in the running app, not only in unit tests: the replay tests, the real tier, and a visual check in an isolated window.
- **Where the line sits:** lower-level choices are made automatically by following the guidelines in the decision records. The questions that come back to you are about what the feature should be, not how to build it.

## Mozaic's own linters for extensions

**Now Release 1 work:** slice 6, with the audit's findings and D167's publish rule as candidates (`release-1.md`, `audit-extensions.md`).

> "i would love to come up with our own hand-spun linters/etc. for these packages. anything that we know is not clean code / extensions as a result of our findings from these tests. obviously, I want to be included on whatever lints are put in here"

- **Goal:** checks, in the generator, `mozaic test`, or a lint pass, that catch what the tests and reviews have already shown to be wrong in an extension, so the same mistake can't come back.
- **Autumn approves every lint.** Each one is proposed with the finding behind it and an example it would catch, and nothing is added without a yes.
- **Candidates from findings so far:**
  - Output and other large text go through the content store, never inline in a logged fact or request (D104).
  - A record shape meant for TOML (settings) holds no variants, tuples, or `list<u8>`. The generator already refuses these (D106).
  - A WIT file loads only the packages it uses, so an unrelated package can't break it. The loader already does this.
  - An agent reactor handles session-level ACP updates (mode, config options) whether or not a turn is running. One was found being dropped between turns.
  - A session's end is logged from one place only, and a new session waits for the one it replaces. One was found racing, and its end got the wrong reason.
  - Every raw request sent in tests names every field, `null` included, since requests are checked against the WIT.
  - Tests never approve an agent's permission request; they reject or cancel it.
  - Tests that run a real shell use a throwaway `HOME`.
  - Mozaic's WIT names a keyword by shortening it (`strm`, `typ`, `pkg`, `chr`, `flgs`), never with a `%` escape (ADR 0018).

## Agent → Send to: anything, to any agent
> "backlog an agent feature: I want "agent > send to" to be able to send anything to the agent. agent-agent messages between instances would be so much easier like this" (2026-11-16)

- **Goal:** one Send to… action that takes whatever is in front of you (a selection, a block's output, a file, a panel, another agent's answer) and sends it to the agent you pick, in any terminal, not only the one it came from. The same path lets one agent message another, so two Claude instances can hand work to each other.
- **What it builds on:**
  - The agent already takes `prompt` as a request, and the right-click Agent menu has Prompt… and Copy as context (D132), with excerpts attached the way `| @` attaches output (D104).
  - D149 lets an extension offer a request as an MCP tool, so a `[[tool]]` on the agent's `prompt` (or a new `send-to` request naming the target terminal) gives Claude a "send to another agent" tool with no new mechanism.
  - Release 1's `[[block-action]]` and `[[command]]` points carry the menu items (D155), and D167 says the agent should publish this as a request anyway.
- **Starting thoughts, none chosen yet:**
  - Send to… lists the agents running in this workspace (then all workspaces), each by its terminal's name and folder.
  - What's sent arrives the way a quoted excerpt does today, with where it came from, so the receiving agent knows which agent or block it's from.
  - An agent-to-agent message is shown in both streams, so you can follow the conversation.
- **When:** after Release 1's `[[block-action]]` and `[[command]]` points exist (D165).

## Icons for file types
> "add to backlog: I want icons for different file types!" (2026-11-16)

- **Goal:** each file shows an icon for its type (Rust, TypeScript, Markdown, TOML, WIT, images, folders) wherever files appear: file panel headers and tabs, the Files app, the list view, Claude's tool rows and file links, and the Customize… builder's problem rows.
- **What it builds on:**
  - The file extension owns file types, and the plan already gives it a `[[viewer]]` point by file type (release-1.md, "Every extension publishes its domain"). An icon is one more thing a file type declares, so a `[[file-type]]` table (extensions, names, icon, optional viewer) keeps one place per type, and any extension can add types for its own files.
  - Themes give the icon colors (D170 roles), so icons follow the theme.
- **Starting thoughts, none chosen yet:**
  - Where the icon artwork comes from: a small set drawn in Mozaic's own style, an open icon set bundled with the file extension, or each `[[file-type]]` naming an SVG in its extension's folder.
  - A fallback icon for anything unknown, and folder icons that open and close.
- **When:** through the file extension's points (D165), after `[[viewer]]` exists; the Files app moves to the file extension in slice 3.

## Tests that wait on the machine
- **Seen (2026-11-16):** the two file-watch daemon tests (`files::a_window_hears_when_an_open_file_changes_on_disk`, `files::a_file_panel_reads_saves_and_refuses_to_overwrite_a_change_it_hasnt_seen`) time out on all three tries when the load average is above about 15, before and after the day's changes alike, and pass on their own when it's lower. `mozaic-host`'s watching test also runs slow then.
- **Seen again (2026-11-17):** `mozaic-host`'s watching test timed out with `target/debug/deps` at about 820,000 files and `fseventsd` stuck in the kernel. After D178 emptied that folder, every file-watch test passed in four full runs in a row, one of them a full rebuild.
- **Starting thoughts:** give the daemon tests' watching a longer patience than their 20 s answer timeout, or run the file tests in a group of their own so they don't share FSEvents with the rest; and once, find what in `load` waits so long under load.

## Agents that start agents
Came up comparing Mozaic with Herdr (herdr.dev), 2026-11-13.

- **Goal:** an agent starts helper agents with a task, sends them more work, and hears back when they finish or need you. Each helper is a terminal with its own session, beside the one that started it, and the whole tree stays on the log: every turn and tool call of every helper, not only its screen.
- **Seen in Herdr:** `hc run --bg <template> "<task>"` starts a helper from a saved role (a command and opening instructions in a Markdown file), `hc send` gives it more work, and `hc wait --children all` waits for them. The parent gets a note when a child needs attention or ends, and children end with their parent unless started with `--outlive-parent`. A parent reads a child by polling its screen (`hc read`).
- **What it builds on:**
  - The agent takes `prompt` as a request, and D149 lets an extension offer a request as an MCP tool, so starting and messaging a helper can be tools Claude calls through `mozaic mcp`.
  - Agent → Send to (above) is the same path for one agent messaging another.
  - Each stream's session resumes after a restart (D113, D114), so helpers come back with their parents.
- **Starting thoughts, none chosen yet:**
  - A `start-session { parent, template, task }` request, with the session's facts naming its parent, so the canvas places helpers beside their parent and attention tells the parent when one finishes or is blocked.
  - Templates as files: a command, a role, and opening instructions. They could be Claude skills instead (Skills, not a separate "recipe" concept).
  - Whether helpers end with their parent, as a setting.
- **When:** after Agent → Send to.

## Sharing extensions through GitHub
Came up comparing Mozaic with Herdr (herdr.dev), 2026-11-13.

- **Goal:** anyone publishes an extension by pushing its folder to GitHub, and anyone finds it, without Mozaic running a server.
- **Seen in Herdr:** a shared mod is a folder with a `RECIPE.md` (what you see, how it behaves, what it's built from, what tripped the build up, and checks that prove a build works) and a `preview.png`, in a public repo with the topic `herdr-mod`; herdr.dev lists it within the hour, and lists 576. Your agent installs one: it reads the brief and every file, says whether the mod reaches the network, runs programs, or reads files outside its folder, and copies it in without overwriting. When the files don't work on your version, the agent rebuilds the mod from the brief.
- **What it builds on:**
  - `mozaic ext add <git url>` with the import review is Release 1 work (D162, D55), and the review reads capabilities from the component's imports (D53) rather than trusting an agent's reading.
  - Customize… and `mozaic ext new` already write an `AGENTS.md` into each extension.
- **Starting thoughts, none chosen yet:**
  - A GitHub topic, `mozaic-extension`, as the gallery's source, so the in-app gallery (After Release 1) is a search, not a service.
  - A brief beside `mozaic.toml` that an agent can rebuild the extension from, which also helps Merge when the shipped extension a copy customizes moves on (D163).
  - A preview image the gallery shows.
- **When:** with the in-app gallery (After Release 1).

## Changing an extension without a build
Came up comparing Mozaic with Herdr (herdr.dev), 2026-11-13.

- **Goal:** the smallest changes need no build. Today every change runs `mozaic build`, which the Extension builder reruns as you save (D173) and which takes seconds.
- **Seen in Herdr:** a mod is one JavaScript file that describes native UI. Saving reloads every copy in place, a broken save keeps the old version running, and `herdr-app check` loads and renders a mod once and exits nonzero with the error. The price: mods run in the window, so they stop when it quits, and they can't build on each other the way facts, queries, and requests let extensions.
- **What D177 changes:** UI is data in Release 1 and no extension JavaScript runs in the window, so Herdr's answer waits for custom window code (After Release 1).
- **Starting thoughts, none chosen yet:**
  - Extensions that are only `mozaic.toml` data (themes, presets, features), loaded with no WIT package or `folds.wasm`. Themes already want this (Themes you can change, follow-ups).
  - When custom window code returns, it reloads on save with no build step, and a check command renders it once and reports the error.

## Agent features to evaluate (D74)

> "it should come generically from the ACP, but I would like to evaluate what features we implement for this."

`claude-agent-acp` advertises these over ACP. Each one got a yes/no/later in M3 planning (2026-11-03):

| Feature | ACP mechanism | Notes | M3 |
|---|---|---|---|
| Modes: default, auto, plan, accept edits, don't ask, bypass permissions, ultracode | session modes | one picker; the agent supplies the list | **yes**, built: the session bar (D108) |
| ⌘. stops a running turn | `session/cancel` | plus a Stop button; Esc stays with the shell (D107) | **yes**, built |
| `/` commands and skills | `available_commands_update` | the `/` input mode (D17) | later: `@ /name` passes through as text, no menu |
| Model, effort, fast mode | session config options | same picker as modes | **yes**, built: the session bar (D108) |
| Context meter | `usage_update` | the mock's meter | **yes**, built: the session bar's right end (D109) |
| Resume past conversations | `session/list`, `session/resume` | Home and restore | **restore only**: a reload, crash, or restart resumes each stream's session once its terminal is in a window (built: D113, D114); browsing waits for Home (M4) |
| Plan view (beyond the approval ask) | `plan` updates | plan-step progress (ADR 0012 open item) | later |
| File edits as diffs | tool-call `diff` content, Claude's `structuredPatch` | in the tool row, unified or split (D110, D111) | **yes**, built |
| Hook output in the stream | Claude `_meta` | hooks already run (verified 2026-11-03) | later |

## After Release 1
Decided out of Release 1 on 2026-11-13 (ADR 0026):
- **Custom window code for extensions (D177's escape hatch):** when the kit and the primitives can't express something, an extension's own JavaScript, built as D157 planned (`mount(element, mz)`, the shared kit, isolation, hot re-import). Revisit with what Release 1's authors couldn't build.
- **An in-app gallery of extensions** (D162): "in the future I want some kind of app or visual in mozaic". Release 1 installs from a git URL.
- **TypeScript backends** through componentize-js (D156).
- **Mozaic-wide preset looks** that span extensions ("Quiet" setting terminal, agent, and attention together). Release 1's presets come from each extension and from you (D161).
- **The stack console (M5)**, built as an ordinary extension through the Build flow (D166).
- **Runtime contribution registration** for contributions that really vary at runtime, such as per-slot tools (D155 supersedes D58 until then).
- **A reactor test hangs under full load (found 2026-11-16):** `mozaic-host::reactors a_reloaded_reactor_starts_fresh_hears_why_and_its_old_work_stops` passed alone every time but hung until nextest's two-minute timeout once with every core busy. Something in the reload path waits without a deadline.

