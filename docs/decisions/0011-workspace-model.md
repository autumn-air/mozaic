# 0011 Workspace model

Status: accepted · Covers: D5, D19, D20, D21, D27, D28, D29, D30, D118, D130, D131, D141, D151

## Context
I use 2–3 workspaces at a time and bounce between them. I keep others open only so I remember them (e.g. Parrot, which I touch about weekly). Visible means clutter; hidden means forgotten. Workspace segmentation also fails in four ways:
- things are shared across contexts
- work drifts
- one-offs pollute workspaces
- one fixed grain never fits

There's also no way to persist or track different kinds of work: tuning configs, writing apps, ticket work, one-offs.

> OcTournament is done. "If I closed the tab, I would honestly just forget about the fact that I did that work."

## Decisions
| # | Topic | Status | Choice |
|---|-------|--------|--------|
| D5 | Top-level unit | accepted | Free-form named workspaces |
| D19 | Remembering | exploring | Shelf + cadence vs snooze vs home dashboard. No strong feeling yet |
| D20 | Panel ownership | exploring | Panels in a global pool; a workspace is a saved arrangement that pulls panels in |
| D21 | Scratch | accepted | Quick overlay: summon a floating terminal or agent, then dismiss it |
| D27 | Done work | exploring | Gallery wall: thumbnail, glyph, one line |
| D28 | Identity at a glance | exploring | Shape of activity (busy, idle, waiting, done) is the only firm pick |
| D29 | Lifecycle | accepted | The app suggests ("looks done, move to the wall?") and I confirm. It never moves flows on its own |
| D30 | Summaries | accepted | An optional extension, not core |

- **D118 (slice 3):** **Closing a panel takes it out of this workspace, and ends its terminal only if no other workspace has it.** A panel only in this workspace closes the way a cmux pane does: its shell ends, and so does the Claude session in it ("the terminal closed"). A panel shared with another workspace leaves this one and keeps running there. When the shell would end while a command is still running, the × asks "Stop what's running and close?" first. This is the same rule the wall's "Remove for good" uses (D27).
- **D130 (slice 3):** **Include panel… brings a panel from another workspace into this one, as the mock has it.** It's on the canvas's right-click menu. A picker opens where you clicked, titled "Include a panel in <workspace>", with a search field.
  - **Shared** lists panels already in two or more other workspaces, each with the workspaces that have it. **By workspace** lists the rest under the one workspace that has them, folded until you open it or search.
  - Clicking a panel, or Enter for the first match, adds it to this workspace at the point you clicked and focuses it. It's the same panel, so a terminal keeps its shell, history, and Claude session in both.
  - Hovering a row shows its full path, which tells apart panels with the same name.
  - **Settled when built:** the mock's "Unassigned" section is left out, because a panel can't be in no workspace: closing it from its last one ends it (D118).
- **D131 (slice 3):** **Each panel type says what adding one does, as the mock's Panel types… has it.** The extension sets the default and `settings.toml` overrides it, under `new-panel` in `[extensions."dev.mozaic.terminal"]` and `[extensions."dev.mozaic.file"]`.
  - **`always-new`,** the default for both: New terminal and Open file… make a new panel, as before.
  - **`new-or-existing`:** when another workspace has one, they open the include picker for that type first ("New terminal, or include one"), with **+ New terminal** or **+ Open a file…** at the top.
  - **`one-shared`:** New terminal goes to the terminal already here, includes one from another workspace, or makes the first. For files it means one panel per file: once you choose a file, it goes to that file's panel here, includes it from another workspace, or opens it.
  - **Settled when built:** this covers the canvas menu's New terminal and Open file…. Files opened from Claude's answers or `mozaic open` keep D121's rule, and a new workspace's first terminal is always new. **Panel types…** on the canvas menu sets it, as the mock has it: a row per panel type with the three choices, saved to `settings.toml` as you click (D83).
- **D141 (slice 3):** **A scratch is a real panel that belongs to no workspace until you keep it.** A Shell scratch is a real terminal, an Ask Claude scratch is a terminal with Claude in it, and a Note is a file panel. The pop-up draws it with the same view the canvas uses. Keep adds that same panel to the current workspace, output and all; Esc closes it, the way closing a panel does.
  - **One shell is kept warm,** so a Shell scratch doesn't wait for a login shell to start.
  - This is the one place a panel is in no workspace, an exception to D130's "a panel can't be in no workspace": a scratch that's closed instead of kept ends.
  - **Built (slice 3):** ⌘P opens the picker: **New scratch** lists each kind, the one used last first, and **Recent** lists past scratches to open again with their text filled in. ⏎ opens a scratch in the pop-up; ⇧⏎ opens it straight into the current workspace as a panel. The Scratch button on the top rail opens the picker too (D142).
  - **The pop-up shows the scratch's own terminal,** and you type at its prompt: Shell at the shell's prompt, Ask Claude in the terminal's Claude field. There's no separate box. **Keep in <workspace>** in its header adds it to the workspace, Change kind goes back to the picker, and Esc closes it, even while typing in the terminal.
  - **Kinds come from extensions,** as `[[scratch]]` in `mozaic.toml`: an `id`, `name`, `hint`, the `panel` kind it opens, and an optional `mode`. `mode = "agent"` opens a terminal's Claude field, and the daemon refuses any other mode. The terminal extension offers **Shell**, and the agent extension offers **Ask Claude** with `mode = "agent"`. Note and HTTP / JSON came with D151.
  - **`mozaic:scratch` (0.2.0) keeps the scratches in the log:** which panels are open scratches, which kind each was chosen as, and the 20 most recent texts. It records a run by hearing the terminal's `block-started` and the agent's `turn-started` for a chosen scratch, so it needs both extensions installed; `run-scratch` remains for a future kind with no terminal. A window closes scratches left open by an earlier window when it starts.
  - **The warm shell** is an open scratch terminal not yet chosen for a kind. It starts with the window, in the folder of the terminal you're in when you open the picker, and a fresh one starts as soon as one is chosen.
  - **The shortcut is ⌘P.** The mock's `` ` `` alone is typed in terminals all the time, and ⌘` is macOS's shortcut for switching windows.

- **D151 (2026-11-13):** **HTTP / JSON is a terminal scratch that runs a command, and Note is a box that adds to one notes file,** as the mock draws them.
  - **A kind can name a `command`** (and an `example` for the placeholder). Its scratch opens a terminal whose input sends what you type to that command, quoted, so `GET http://localhost:3000/x?a=1&b=2` needs no escaping. The block shows the command it ran, and Recent fills the input with what you typed. Only a terminal kind may run a command, and not alongside a `mode`.
  - **HTTP / JSON** (the terminal extension) runs `mozaic http`, which takes `GET url`, `:3000/path` for localhost, or `POST url {"json": 1}`, calls it with `curl`, and prints a status line (`200 OK · 18 ms · application/json · 75 B`) and the body, with JSON indented and colored in its own key order. A 4xx or 5xx fails the block.
  - **Note** (the file extension, `mode = "note"` on a file panel kind) is a text box, not a panel: ⌘⏎ adds it under a dated heading to Settings → File → Notes, or `~/Notes/Mozaic.md`, through the file extension's new `append` request, and ⇧⌘⏎ also opens the notes file beside you. This replaces D141's "a Note is a file panel": a new file per thought would scatter them, and the mock's Note is a box with Save.
  - In a terminal running in Docker, `mozaic http` isn't there, since it's a Mac binary, and `localhost` is the container.

## Still unknown
- What anchors a stream of work. Claude sessions are a bad anchor. A living note appeals, but not as a lot of text.
- Rejected as offered: journal, cross-links, time view.
- A graph or timeline of work clusters is interesting but may overload.

## Consequences
- Whatever wins, the panel model shouldn't assume each panel has exactly one owner.

## Feedback log
- **2026-11-13: D151, Note and HTTP / JSON scratches.** Built after auto-chapters, the last items on the 2026-11-12 list, following the mock's Note (a box with Save) and HTTP / JSON (`GET …` with Send). A dedicated HTTP panel with a request editor and a JSON tree is the deeper version, left for later.
- **Round 1, 2026-11-02:** the workspace view was "WAYYY too much information".
  - Panel cards now show only a title and one status line.
  - "Also in" appears only when a panel is shared.
  - The panel pool is hidden behind "Show pool".
  - The header shows only the name and state.
  - Principle 4 (glanceable, low density) applies to every scene in the next rounds.
- **Round 1, 2026-11-02: Home.**
  > "I really like this dashboard. It's the first thing that has felt actually reasonable… I am hoping for more 2d layouts."
  - Home is now the front-runner for D19.
  - Home has five layouts to compare: Grouped, Matrix (kind × state), Mosaic (size by activity), Free canvas (drag, positions persist), Timeline (staleness).
- **Round 1, 2026-11-02: panel pool.**
  > "This is ASKING for some kind of 2d web surface."
  - New "Surface" view: each workspace is a colored region, and shared panels sit where regions overlap.
  - Dragging a panel into a region adds it to that workspace; dragging it out removes it. Resting workspaces are faded.
  - The list view is kept for comparison.
- **Round 1, 2026-11-02: identity (D28 revised).**
  > "The activity/thumbnail is again, too much clutter… just the color and glyph tho feels like it's not distinguishable enough."
  - Sparklines, the busy pulse, and thumbnails are gone. The only activity mark left is the waiting dot or the count badge.
  - Hues are spread further apart.
  - Two-letter monograms (FI, FO, CX) are the default, with a "Bold glyph" option for comparison.
  - The workspace color shows as a left edge on the selected row and on the stage header.
- **Round 1, 2026-11-02: decisions settled.**
  - **D20 accepted:** "the shared pool is better here." The Owned toggle is gone.
  - Follow-ups: cleaning up panels that sit in no workspace; whether agent panels should share state everywhere the way the stack console does.
  - **D28 accepted:** "I like glyphs more than the monograms." Glyph is the default. tinyKV changed from ■ to ✚ so it doesn't blur with Parrot's ● at small sizes.
- **Round 1, 2026-11-02: Home.**
  > "Im loving this home dashboard TBH."
  - D19 leans strongly toward Home.
  - Open: which Home layout is the favorite (or a mix, e.g. Mosaic sizing on the free canvas)? Can Home fully replace the shelf in the rail?
- **Round 1, 2026-11-02: pool as a graph.**
  > "I was expecting this to be some kind of connected graph or something?"
  - **Graph** is now the default pool view, with Surface and List kept for comparison.
  - Workspaces are pill nodes in their color. Panels are card nodes. Membership is drawn as an edge.
  - Shared panels have several edges (the stack console between Finance UI and Forms UI).
  - Orphan panels are dashed. Resting workspaces are faded.
  - To connect or disconnect, click a panel, then a workspace. Click an edge to cut it. Drag nodes to rearrange.
- **Round 1, 2026-11-02: Home settled.**
  > "Im liking the free canvas as well as the grouped view. Maybe lets have a toggle? Also, feel free to just show me the home dashboard from here on out. Same goes for the glyphs."
  - **D19 accepted:** Home dashboard is how resting work is remembered. Home has one toggle: **Grouped** (default) or **Free canvas**.
  - Removed:
    - Matrix, Mosaic, and Timeline layouts
    - Shelf and Snooze
    - the Monogram option (glyph only)
  - Workspaces opens on Home.
  - Still exploring in this ADR: D21 (scratch overlay) and D27 (the wall).
- **Round 1, 2026-11-02: show only what's shared.**
  > "I dont really wanna see every single panel… the [stack] console making sense to be shared… but something like the 'Parrot' workspace having a 'Parrot Shell' doesn't really make sense to me."
  - The pool Graph and Surface show only **shared** panels (2+ workspaces) and **loose** panels (none).
  - Panels that belong to just one workspace fold into that workspace's node as a **+N** count.
  - Click a workspace node to see its folded panels when you want to share one.
  - Once a panel gains a second workspace, it becomes a visible node.
  - Implication for the model: "private to one workspace" is the default. Sharing is the exception the UI surfaces.
- **Round 1, 2026-11-02: graph confirmed.**
  > "Im LOVING this graph view wow."
  - **The Graph view (shared and loose panels only, +N folding) is the accepted pool view.** Surface and List stay for now as alternatives and may be removed later.
  - Possible next steps if wanted: group workspaces by kind; pull the current workspace's panels toward the center.
- **Round 1, 2026-11-02: the pool lives on Home.**
  > "Could the 'pool' view just be the home page?… if the pool view will be the same for each workspace, it should just be the home page."
  - Home's toggle is now **Grouped** (default) / **Pool**. Pool keeps its Graph / Surface / List switch, with Graph as the default.
  - Free canvas on Home folds into Pool, since workspace nodes in the graph can already be dragged and stay put.
  - Workspace pages lose the pool section and keep just their panels, plus an **Add panel…** picker. The picker lists every other panel and where it already lives, or "loose".
  - Pool highlights the workspace you last opened.
- **Round 1, 2026-11-02: Surface removed, List reworked.**
  > "I dont want this surface view." · "This list view just doesn't make sense."
  - **Surface is gone.** Pool is now **Graph** (default) / **List**.
  - List shows the same thing as the graph, as rows:
    - **Shared** panels, then **Loose** panels
    - each row names its workspaces by glyph and name, with × to remove one and **+ Add to…** to add one
    - one line counts the panels that live in just one workspace, so they stay out of the way
- **Round 1, 2026-11-02: graph gestures and sharing policy.**
  > "Double click to expand a list of nodes… command click one node with another node… What happens if I don't always know that something could (or even should!) be shared?… right click to add new nodes… different settings for how sharing happens: 1. always create new 2. create new, or share from a chosen list 3. always shared (i.e., it's like a singleton)."
  - **Double-click** a workspace to expand or collapse its own panels. Single click stays for selecting.
  - **⌘-click two nodes:**
    - workspace + workspace opens a picker to share the first workspace's panels into the second
    - panel + workspace links them directly
  - **Right-click empty graph space** opens a menu of panel types. Each type follows its sharing policy:
    1. **Always new** (terminal): a new loose node appears; click a workspace to place it.
    2. **New or share** (agent, doc): a picker lists existing panels of that type and where they live, plus "Create new". This catches "it already existed" before you make a duplicate.
    3. **Singleton** (the stack console): selects the one that exists, so connecting it is one click.
  - Proposed and not mocked yet: flag likely duplicates after the fact as a loose suggestion, e.g. two agents referencing the same PR.
- **Round 1, 2026-11-02: scratch and the wall.**
  > "Im imaging this button be right next to 'ask' like. 'Ask' and 'Ask & Keep'." · "Can the wall also just be like Home's View? Except… archive something from the wall… 'I know that I will NEVER use this again'."
  - **D21 accepted (scratch overlay).** The input row has **Ask** / **Ask & Keep** (in shell mode, **Run** / **Run & Keep**). Keep turns the result into a panel in the current workspace. The separate "Keep as panel" header button is gone.
  - **D27 accepted (the wall).** The wall uses Home's compact card grid, newest first, each card showing its finish date. Each card has **Reopen** and **Remove for good**.
    - Remove asks for an inline confirmation.
    - It deletes the workspace and any panels only it used. Panels shared with another workspace stay with that workspace.
    - It's a real delete, not a hidden archive. Revisit if a recoverable archive is wanted.
- **Round 1, 2026-11-02: pool graph and list refinements.**
  - > "Again, I want to be able to zoom in/out here."
    - The pool graph pans and zooms like the canvas: drag empty space to pan, scroll to move, ⌘/Ctrl + scroll to zoom, plus −/%/+ and Fit all.
  - > "If I command drag a workspace, I want to move all of the nodes connected to it."
    - ⌘-drag on a workspace carries every connected panel, shared ones included.
    - ⌘-click without moving still starts a share or link.
  - > "Make sure 'loose' here is categorized by workspace… easy to collapse / open" · "I dont really like this" (the "N panels live in just one workspace" line).
    - Pool List is now a tree:
      - **Shared** rows, with named owners
      - **By workspace**: collapsible tiers holding each workspace's own panels
      - **Unassigned** at the bottom
    - The filler line is gone.
- **Round 1, 2026-11-02: scratch is an extension.**
  > "I hope that scratch is an extension… hitting the scratch keyboard shortcut, opening a command-palette-like interface where I choose what scratch I want."
  - **`** opens a picker:
    - **New scratch:** Shell, Ask Claude, Note, HTTP / JSON. Each comes from an extension.
    - **Recent:** past scratches, so you can reopen one.
  - The last kind is listed first, so **`** then **⏎** reopens it.
  - The sheet's button pair follows the kind: Run / Run & Keep, Ask / Ask & Keep, Save / Save & Keep, Send / Send & Keep.
  - "Change kind" (or **`** again) goes back to the picker.
- **Round 1, 2026-11-02: deselect.**
  > "If I command click, and click something that isn't a panel, I want whatever I selected to be deselected."
  - A plain click on a workspace clears a pending ⌘-click. A plain click on empty graph space clears any selection or expansion.
- **Round 1, 2026-11-02: defaults and the wall.**
  - > "I want pool to be the default option."
    - Home opens on **Pool → Graph**.
  - > "The wall should have the same visualization as 'home'."
    - The wall uses Home's grouped-by-kind cards with "Finished <month>" as the status line. Reopen and Remove for good appear on hover.
  - > "Enter just opens it as a scratch, shift-enter makes it as a panel!"
    - In the scratch picker, ⏎ (or click) opens a scratch, and ⇧⏎ (or ⇧-click) adds it as a panel in the current workspace. The picker's footer shows both.
- **Round 1, 2026-11-03: the pool list is direct manipulation.**
  > "I would love to drag and drop the panels in 'by workspace'. I also would like to be able to right click a work space and either open it, or add a new panel. I don't want the little x."
  - **Drag a panel row onto a workspace** to move it there. Hold **⌥** while dropping to share it instead. A row from Shared or Unassigned is always added.
  - **Right-click a workspace:** Open workspace · New panel › (each type) · Include panel › (panels not yet there).
  - **Right-click a panel row:** Remove from (one or each owner) · Add to › · Open in ›.
  - The × buttons and the "+ Add to…" buttons are gone.
- **Round 1, 2026-11-03: Include Panel uses the pool list's shape.**
  > "I want the 'include panel' dropdown to give me some kind of picker that is similar to the home page's list view."
  - Include Panel… opens a picker with search and the same sections as Home → Pool → List: **Shared** (with owners), **By workspace** (collapsible tiers), and **Unassigned**.
  - It lists only panels not already in this workspace. Picking one places it where you right-clicked.
  - When a type's rule is "new or include", the picker leads with **+ New <type>**.
  - Fix: a click that focuses a panel or lands on empty canvas now closes any open picker.
- **Round 1, 2026-11-03: naming, pool list, wall.**
  > "right clicking the text here lets me rename it" · "if I double click, I rename the text please" · "double clicking the name lets me rename. double clicking anywhere else lets me open" · "Why is the wall not the same 'grouped' 'canvas' view here?" · "I want to be able to double click one of these, open the canvas tab for it, and still be able to close it without ever taking it off the wall"
  - Workspaces rename by double-clicking their name in the rail, or Rename on right-click. Pool list rows and tier headers follow the same rule: double-click the name to rename, elsewhere to open.
  - Panel rows' right-click menu leads with **Open** (a submenu when shared) and **Open in new tab**. Rows can be dragged into **Unassigned** to take them out of every workspace.
  - In the pool graph, expanded workspaces stay expanded until collapsed; linking a panel to a collapsed workspace expands it.
  - The wall has the same **Grouped / Pool** toggle as Home. Double-clicking a wall item opens a read-only canvas tab; closing it leaves the item on the wall, and Reopen is still the only way back.
- **Round 1 (late), 2026-11-03: pool graph and wall details.**
  > "sometimes expanding a workspace accidentally severs a connection" · "some kind of 'expand all' and 'collapse all' would be great here" · "please let me MOVE AROUND at least" · "this prompt shouldnt show when a workspace is in the wall"
  - Clicking a link line does nothing. Cut a link with the × at its midpoint or right-click → Disconnect; ⌘Z puts it back.
  - The graph has **Expand all / Collapse all**, and edges are never clipped.
  - A wall item's peek canvas pans and zooms like any canvas, and shows no prompts or pickers.
- **Slice 3, 2026-11-10: D118, what closing a panel does.** Three options were offered: take it out of this workspace and leave its shell running in the pool, end the terminal everywhere, or take it out and end the shell only when no other workspace has it. Autumn chose the last:
  > "c"
  - **Chosen over leaving the shell running in the pool,** which fits sharing, but until Home exists a closed shell would keep running where you can't see it.
  - **Chosen over ending it everywhere,** which leaves nothing running, but closing a shared panel would end it in every workspace.
  - **Settled when built:** a shell that exits on its own also ends its Claude session, not just one closed with ×.
- **Slice 3, 2026-11-11: D130, including a panel from another workspace.** It was the next item on slice 3's list (the panel pool), and Autumn said to go on with it after the D129 changes:
  > "continue"
  - Built from the mock's include picker without further questions.
- **Slice 3, 2026-11-11: D131, what adding a panel does.** Offered next as a setting per panel type with "always new" as the default, from the mock's Panel types…. Autumn said:
  > "continue"
  - The values follow the mock's three choices. "One, shared" means one panel per file for files, since one file panel in all would make no sense.
- **Slice 3, 2026-11-11: D141, what a scratch is underneath.** Three options were offered: a real panel in no workspace until kept, throwaway output held in the window that Keep runs again, or a hidden panel in the current workspace from the start. Autumn chose the real panel:
  > "a. would love to keep a shell warm tho"
  - **Chosen over throwaway output in the window,** which opens fastest and writes nothing to the log, but Keep would run the input twice, each kind would need its own output view, and recent scratches would live in one window.
  - **Chosen over a hidden panel in the current workspace,** where Keep only removes a mark, but every scratch, even a thrown-away one, would be written into the workspace's history and tied to the workspace you were in.
  - The warm shell answers the real panel's cost, a login shell's start for each Shell scratch.
- **Slice 3 feel test, 2026-11-11: ⌘P opens the scratch picker.** Built with ⌃`, then:
  > "the key should be cmd + `" · "make it some other cmd key then" · "just do cmd p. its a command palette"
  - ⌘` is macOS's "Move focus to next window", so Mozaic may never see it.
  - Autumn calls the picker a command palette, so slice 5's command palette (D58) grows from it rather than becoming a second picker.
- **Slice 3 feel test, 2026-11-11: type in the scratch's terminal.** Looking at an Ask Claude scratch with its own box under the terminal:
  > "for "ask" for scratch the terminal should replace this prompt text"
  - The box went for both kinds, since Shell showed the same two prompts. Ask Claude opens the terminal's Claude field; Shell leaves you at the shell's prompt.
  - With no box, ⇧⏎ in the sheet had nothing to attach to, so keeping is a header button, and ⇧⏎ in the picker opens a scratch straight into the workspace.
  - Built when the box went: the agent's `plain-prompt` request is gone, and kinds lost `placeholder`, `verb`, and `request` for `mode`.
