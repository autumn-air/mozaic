# 0022 Extension API surface

Status: accepted · Covers: D58–D61, D149, D170, D172, D175

## Context
ADRs 0016 and 0021 say what an extension is and how it loads. This ADR covers where it plugs in.

## Contribution points
| Contribution | Declarative from WASM | TS bundle |
|---|---|---|
| Command (palette, palette repeat) | ✓ | |
| Menu item (block ⋮, right-click, git ⋮) | ✓ | |
| Block action, with visibility (Always / Detailed / Hover / Menu) | ✓ | |
| Badge or signal (ADR 0007) | ✓ | |
| Prompt-line slot (branch dropdown, host switch) | ✓ simple | ✓ custom |
| Input mode, by prefix (`@`, `/`, `?`) | ✓ | |
| Scratch kind (ADR 0003) | ✓ | |
| Panel type, with sharing policy | | ✓ |
| Block renderer | ✓ structured output kit | ✓ custom |
| Layout provider (ADR 0004), including session views | | ✓ |
| Workspace generator (ADR 0006) | ✓ | |
| Setting | ✓ | |
| MCP tool (D40) | ✓ | |

## Decision
- **D58 (superseded by D155, ADR 0026):** **Contributions are registered at runtime, as events.** Reactors emit `contribution.registered` and `contribution.withdrawn` facts, and a core fold keeps the registry. Contributions can come and go (per-slot stack commands), and the bus inspector shows all of them.
- **D59:** **Renderer conflicts: priority, plus "Render as…".** Renderers declare matchers (command pattern, output type, agent tool kind) and a priority. The highest priority wins. A block's ⋮ menu offers "Render as…" to switch, and the choice is remembered per matcher.
- **D60:** **The structured output kit is semantic types plus a thin layout layer.** Extensions emit what the data *is*, and core owns how it looks.
  - Agents read the typed payload through MCP (`read_block`) instead of a screen dump.
  - A Problems view, copy as Markdown/CSV, `?` search, and select → send work on every extension's output.
  - Every render carries a one-line `summary`. Compact shows it, Detailed shows the kit, and Raw shows the original terminal text (D26).
- **D61:** **The MVP node set:**
  - Inline: `text` (tone, weight), `code`, `path` (file:line:col, opens), `link`, `chip`, `dot`, `secret` (masked, click to reveal, masked in agent reads unless revealed)
  - Layout: `stack`, `row`, `section` (title, count, collapsed)
  - Data: `table` (typed columns), `kv`, `tree` (collapsible JSON/YAML, lazy)
  - Domain: `diagnostic` (severity, path, line, message, code), `summary` (tone-colored counts plus an optional ratio bar), `diff` (files → hunks, shared with ACP `fs` edits), `image` (by reference to a daemon-stored blob, never inline in an event)
  - Any node can carry `actions` (each names a request event) and a `flag` (tone plus a note, for the flag lens).
  - A new node goes in only when at least two extensions need it.

- **D149 (2026-11-13):** **An extension offers MCP tools by listing its own WIT queries and requests in `mozaic.toml`,** one `[[tool]]` table each, with `function` and an optional fixed `stream`.
  - Mozaic's MCP server (D146) lists them beside its built-in tools, named `<extension>_<function>` (`git_current_repo`). The function's WIT doc comment is the description, and its parameters become the input schema, from the same shape description the Settings screen draws. A tool without a fixed stream runs on the terminal Claude is in, or the one its `terminal` argument names.
  - **A query reads and a request acts.** The agent passes two servers, `mozaic` with every read and `mozaic-act` with every action, so a permission rule can name the reads alone: Settings → Agent → Quiet reads sends Claude Code `allowedTools: ["mcp__mozaic"]`, and actions still ask. It's off until you turn it on.
  - The daemon refuses to load an extension whose `[[tool]]` names something that isn't a query or request, and windows and the CLI get the list with `list-tools`.
  - The git extension offers `current-repo` and `switch-branch`, which replaces the CLI's `git_status`.
  - **Static, not runtime registration (D58):** tools are known when an extension loads, and runtime contributions aren't built yet. Per-slot tools would need D58.

- **D170 (2026-11-16):** **The window learns every kind of contribution through one message, `list-contributions(kind)`.** The daemon answers with each extension's `[[kind]]` tables from `mozaic.toml`, as JSON. Each kind's shape is a record in `mozaic:ui` (the first is `theme`), and the daemon checks every table against it when the extension loads, the way it checks settings, so a malformed one stops that extension loading with the reason. A new kind needs its WIT shape, a line in the daemon's list of kinds, and the window code that uses it, but no change to the window protocol. `list-sections`, `list-scratches`, and `list-tools` fold into it over time.

- **D172 (2026-11-16):** **Extensions put UI into Mozaic as items in places.** Whoever owns a part of the window declares **places** in it (`[[place]]`: an id, a scope, and what belongs there), and any extension fills a place with **items** (`[[item]]`: the place, as `package/place`, and one of its own queries). An item's query is watched on the place's scope (a terminal place watches it on that terminal's stream, so a fold answers it and it updates live), and answers `mozaic:ui`'s `item`, or none to hide it: text, a detail, a tone, and a menu whose entries send a request, ask for a line of text then send one, open a link, or copy text, plus `more`, a request whose reply adds entries when the menu opens. A prompt-line segment, a block action, a rail button, a palette command, and a sidebar app become the same thing in different places, so `[[section]]` and `[[scratch]]` fold into items over time, and extensions offer places of their own (D138). The daemon checks at load that each item's query exists and, once everything is loaded, that its place does; an item whose place is missing is left out with a problem.
- **D175 (2026-11-16):** **An app opens where it fits: in a sidebar, as a dialog like Settings, or as a panel on the canvas.** A `[[section]]` says which with `opens` (`sidebar` by default), and you can move any app, built-in or offered, from its rail button's menu; your choices live in canvas's `sidebar-apps`, `dialog-apps`, and `panel-apps`. A panel app is a `mozaic:app` panel named `app:<app>`, so a workspace template can include one. Extensions opens as a dialog (a panel since D257, ADR 0026) and the Extension builder as a panel, which puts its build status in an extension's workspace.

## Consequences
- Nothing is known about an extension before its reactor runs. All extensions load at startup.
- The registry is ordinary folded state, so restoring and replaying it need nothing special.
- Each kit node is a core renderer to theme and make accessible. The two-extension rule keeps that list short.
- `image` needs a content-addressed blob store in the daemon, so events stay small.

## Options considered
- **Registration:** static in `mozaic.toml` (VS Code style, allows lazy activation), or both static and runtime.
- **Renderer conflicts:** ask once and save the choice, or stack every match as tabs.
- **Kit shape:** a pure view tree (flexible, but meaningless to core and agents), or pure semantic types (no grouping or ordering).
- **Left out of the MVP kit:** `progress` (live percent or steps).

## Feedback log
- **2026-11-13: D149, extension tools.** After the MCP server's first version, Autumn asked for extensions to reach it, then the setting:
  > "MCP should also support extensions, but after that, you can add the setting."

  Three options were offered: the manifest naming queries and requests (recommended), a new `interface tools` in WIT, and runtime registration. Autumn deferred the choice ("right, we can work more on adding more functionality to MCP later"), then said to continue once containers were done, so the recommendation was built.
  - **Chosen over `interface tools`,** which would make every tool a reactor call, so an extension with only folds couldn't offer reads, and add a third kind of function for the generator and daemon.
  - **Chosen over runtime registration,** whose schemas would be written by hand and which needs D58, not built yet.
- **M1 interview, 2026-11-03.** Runtime registration and priority + "Render as…" accepted. The structured output kit is in the MVP. Semantic plus thin layout chosen; `tree`, `secret`, and `image` added to the proposed set.
- **2026-11-13: D58 superseded by D155.** Release 1's See flow needs to show what an extension adds before it runs, and every contribution built so far (`[[section]]`, `[[scratch]]`, `[[tool]]`) is a static table already. Contributions are manifest tables, checked at load; runtime registration waits for something that varies at runtime, such as per-slot tools (ADR 0026).
- **Release 1, 2026-11-16: D170, one message for every kind of contribution.** Before the first new kind (`[[theme]]`), three options were offered: one generic message whose kinds are checked against WIT shapes (recommended), the window reading contributions from the catalog, or a message per kind as `list-sections` and `list-scratches` are. Autumn said:
  > "a"
  - **Chosen over reading the catalog,** a single source the Extensions app already watches, but the window's look would depend on the catalog extension being installed and healthy, and the catalog record would grow with every kind.
  - **Chosen over a message per kind,** simple and typed, but every new kind would change the window protocol, which is core.
- **Release 1, 2026-11-16: D172, places and items.** Before `[[chip]]` was built:
  > "TBH the whole "chip" thing feels like a hack job. doesn't feel cohesive"
  - After the prompt line was chosen (D171), a `[[segment]]` kind for it was proposed, and Autumn asked:
    > "why is it a special setting for just chips? Like, this feels too hyperspecific for what I want it to be in the future"
  - Three options were offered: places that extensions declare and items that fill them (recommended), the same with only Mozaic's own places, or one kind per place sharing one shape. Autumn said:
    > "a."
  - **Chosen over places owned only by Mozaic,** simpler, but extensions couldn't offer places of their own, against D138.
  - **Chosen over one kind per place,** the least abstract, but each spot would get its own kind, which is what felt hyperspecific.
  - **Settled when built:** an item's query runs on the place's scope (the terminal's stream for a terminal place), the item vocabulary lives in `mozaic:ui`, and entries can ask for text, open a link, or copy, besides sending a request.
- **Release 1, 2026-11-16: D175, where an app opens.** While Customize… was being checked, Autumn said:
  > "some extensions shouldnt be in side bar form. like the extensions extension should just be a tab/pane or maybe like the popup like the settings page"
  - Both of the places Autumn named became choices, with the sidebar kept, as a setting per app with the extension's own default rather than a question, following how Mozaic handles alternatives in its UI.
