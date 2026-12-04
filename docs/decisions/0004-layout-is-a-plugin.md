# 0004 Layout is a plugin

Status: accepted · Covers: D9, D115, D116, D117, D120, D122, D128, D133, D134, D135, D136, D137, D140, D142

## Context
I want tiling, but also fixed sidebars and menu bars. An infinite canvas and floating overlays might be nice. I'm not sure which, so the choice can't be baked in.

## Decision
- **D9:** Core defines only "a region hosts panels." Tiling, fixed chrome, canvas, and overlays are **layout providers** supplied by extensions.

- **D115 (slice 3):** **The canvas is the default layout provider, and slice 3 starts with it and workspaces together, kept thin.** The rail lists workspaces with their glyph tiles, and you can create, rename, and switch between them. Each workspace is a canvas of terminal panels you can place, drag, resize, pan, zoom, and focus. All of it lives in the log (`mozaic:workspace` and `mozaic:canvas`, D62) and comes back on relaunch. Groups, tabs, Home and the pool graph, doc panels, and layout files come after.
  - **Settled when built (2026-11-10):**
    - Esc stays with the terminal rather than releasing a panel's focus, as D107 keeps it for the shell and its programs. The mock's panels weren't real terminals, and vim needs Esc. Clicking empty canvas releases focus.
    - A panel takes focus when the press is released, so dragging an unfocused panel moves it without first handing it the keyboard.
    - On first launch, a "Main" workspace is made holding the terminal the window used before, so nothing you had disappears.
    - Terminal text is drawn at the zoomed resolution, so it stays sharp when zoomed in.
  - **Tabs, built 2026-11-10** (as the mock has them): ⤢ in a panel's header, or double-clicking its title, opens it as a tab. The canvas is the first tab in one strip. **Tile tabs ▾** shows the panel tabs one at a time, side by side, 2 × 2, or as main + stack, where the active tab is the main one. Each tiled pane has **Only this** and ×, and clicking a pane gives it the keyboard. Closing a tab leaves the panel on the canvas. Tabs, the active one, and the tiling are kept in the log (`mozaic:canvas` 0.2.0) and come back on relaunch. **Tiling settings…** in **Tile tabs ▾** sets the gap between panes (Tight 4, Normal 10, Airy 20 px) and the main + stack split (50/50, 60/40, 70/30), as the mock's Tab tiling has them, saved as `tile-gap` and `main-share` under `[extensions."dev.mozaic.canvas"]`. The defaults are the mock's, 10 px and 60/40.
- **D116 (slice 3):** **Three thin rails frame the window: a column on the left, a column on the right, and the title bar as the top row.** Each holds small icon buttons and toggles. For now the left rail's one button opens and closes the workspaces tab, and the title bar holds the Explain toggle for tool calls. The right rail is empty. The tab's state is remembered per window.
  - **Since D140** both side rails hold app buttons, and the workspaces tab is the Workspaces app, open or closed like any other. **Since D142** the title bar is a rail too.
- **D120 (slice 3):** **One file panel is both the doc panel and a general text editor.** Any text file opens in it. Files with a reading view, Markdown for now, get a Read/Edit switch in the header and open in Read. Every other file opens straight in the editor, with no switch. The editor is CodeMirror 6, with a Frappé theme, the language picked from the file name, and ⌘S to save.
  - The `mozaic:file` extension reads and saves through WASI. File text travels through the content store, so it never sits in the log, and the log only records that a file was opened, its view, and that it was saved.
  - A save is refused when the file changed on disk since you started editing. The panel then offers Reload or Save mine.
  - The daemon watches each open file's folder with FSEvents and tells the reactor when that file changes (A5.1), so a change shows within milliseconds, including a save that writes a new file and renames it over the old one. Until slice 3's FSEvents work, the reactor checked every second. A change reloads the panel, or, when you have unsaved edits, says so and offers Reload or Keep mine.
  - Unsaved edits belong to the panel, not to one view of it, so they survive moving between the canvas and a tab. Closing a panel with unsaved edits asks first.
  - Right-click the canvas → **Open file…** picks a file with the macOS dialog.
  - **`mozaic open <file>`** in a Mozaic terminal opens the file beside that terminal: on the canvas to its right, or as the next tab when tabs are showing. The plan called it `mz open`; it joined the existing `mozaic` command instead (`mozaic test`, `mozaic stop`). Each Mozaic shell knows its terminal (`MOZAIC_TERMINAL`) and the socket (`MOZAIC_SOCKET`), and the zsh integration adds the `mozaic` folder to `PATH`. It sends `mozaic:file/open`, which checks the file and tells windows. A window opens it in the workspace it shows.
  - **A link in a rendered doc to a local file** (`[the app](app.rs)`, relative to the doc) opens that file beside the doc. Web links still open in your browser. Images are D134's.
- **D122 (slice 3):** **Groups, as the mock has them.** A workspace's panels gather into named, colored groups, one group per panel in each workspace.
  - **⌘-drag a box** over panels on the canvas to group them. A box that overlaps a group's frame adds the panels to that group instead. A new group's name field opens at once, and Enter keeps "Group N".
  - **On the canvas a group is a dashed frame** around its panels, in its color, with ▾, its name, and how many panels it holds. Drag the header to move every panel in it. ▾ folds the group to a chip and hides its panels. Double-click the name to rename it.
  - **Right-click the header** for Rename, Collapse or Expand, a color (any but the workspace's own), and Unlink panels. Right-click a grouped panel's header to unlink just that panel.
  - **A group left with one panel or none, after panels leave it, dissolves.** One made from a single panel stays, so you can add to it.
  - **The group tree is the workspace's** (`mozaic:workspace` 0.3.0): names, colors, and members, which every layout reads, as round 1 below set out. **Folding and placement are the canvas's** (`mozaic:canvas` 0.3.0): `place-panels` moves a whole group in one event, and `collapse-group` folds it.
  - **Settled when built:** dragging a frame's empty area pans the canvas, since only the header is a handle. The box doesn't select text in the panels it crosses. Going to a file in a folded group opens the group.
  - **Clicking or dragging a group's header, or expanding it, brings all its panels to the front,** as focusing one panel does.
  - **List view** (as the mock has it): **Canvas | List** in the tab strip, remembered per workspace (`mozaic:canvas` 0.4.0, where the case is `lst`, since `list` is a WIT keyword). The first tab takes the view's name. List shows each group as a section in its color, with a row per panel and its type, then "Not in a group".
    - Drag a row between sections to regroup it. On the canvas it moves under the group's frame, or clear of every panel when it leaves a group.
    - Double-click a row to open it as a tab, a group's name to rename it, or elsewhere on its header to open all its panels. They tile side by side when no other tabs are open.
    - Right-click a header or a grouped row for the same menus as on the canvas.
  - **Not yet:** suggested groups, renaming a panel from the list (panels have no names of their own yet), and regrouping from the keyboard.
- **D128 (slice 3):** **A right sidebar of sections, opened from the right rail.** The right rail's button shows and hides it beside the workspace, remembered per window like the workspaces tab. It starts hidden, where the mock shows it, because its one section is a hint until it's used.
  - **Ask Claude is its first section.** With the agent's `prompt-box = "sidebar"`, a third value beside D127's `floating` and `footer`, Tell Claude… and **@** fill it and open the sidebar if it's closed. It shows where the feedback goes with ▾, the excerpt's label and text, and a field with Send and Cancel: Enter sends, Shift-Enter starts a new line, Esc cancels. Starting another one replaces it. Under the other settings the section says how to bring the box here.
  - **Since D129** the section is a composer for one terminal: excerpt cards, a field, and Send, with Prompt…, Add as context, and Ask about this all opening it, and `sidebar` is the default.
  - **Its toggle is the window's own, like the workspaces toggle,** so it isn't D117's second button. Rail buttons from extensions still wait for an extension that offers one.
  - **Since D136** the sidebar is arranged: sections are added, moved, and removed, globally or for one workspace.
- **D133 (slice 3):** **A panel's ⋮ holds its actions, and which ones depend on where it's shown.** On the canvas, ⋮ in a panel's title bar, or a right-click on the title bar, offers the mock's panel menu: Open as tab, Collapse or Expand, and Unlink from its group when it's in one.
  - **Collapse folds a panel to its title bar** (`mozaic:canvas` 0.5.0, `collapse-panel`), kept per workspace like a folded group. It keeps its size for when it's expanded, and its group's frame fits the title bar. Its tools hide while it's folded.
  - **Settled when built:** ⋮ sits beside ⤢ and ×, which stay. Tabs and the list get their own items once there's an action that fits them. Rename waits until panels have names of their own.
- **D134 (slice 3):** **A rendered doc's local images come through the daemon** (A5.2), the way its text does. For `![](diagram.png)`, relative to the doc, by full path, or as a `file://` link, the window asks the file extension's `image` request (`mozaic:file` 0.3.0), which reads the image into the content store, and then reads the bytes back with the window's `read-bytes` message and shows them from a `blob:` URL.
  - **Only images:** PNG, JPEG, GIF, WebP, SVG, AVIF, BMP, and ICO up to 20 MB. Anything else, or a file that isn't there, shows "Couldn't show diagram.png" with the reason on hover.
  - Web images stay blocked, as before: the window's content policy allows only its own files and `blob:` images.
  - **Settled when built:** an image is fetched each time the doc is drawn and kept by its hash, so a doc that changes shows the image as it is then. An image changing on its own doesn't redraw the doc yet.
- **D135 (slice 3):** **The canvas suggests a group, as the mock does.** When ungrouped panels belong together, a pill at the canvas's bottom left asks, for example "Group the 2 **finance** panels? Same folder." **Group** makes the group, named for their folder; **Not now** hides that suggestion for good in this window.
  - **What belongs together:** terminals in the same folder, other than your home folder, where most terminals start; and a file with the terminal it opened from (D123's links). One suggestion shows at a time.
  - **A setting turns it off:** `suggest-groups = false` under `[extensions."dev.mozaic.canvas"]`.
  - **Settled when built:** what you dismissed is kept by the window, per set of panels, rather than in the log. The pill sits in the canvas's free corner rather than above the panels, as the mock has it: above a panel it hid under Canvas | List or ran off the edge, depending on where the panel was.
- **D136 (slice 3):** **The sidebar holds apps, each with its own button on the right rail, and any number can be open at once.** Clicking an app's button opens it, at the end of the column, and scrolls to it; clicking again, or its ×, closes it. Open apps stack in one column that scrolls between them, snapping to each app's top. The sidebar shows while any app is open, so the rail no longer has a separate sidebar button.
  - **Claude is an app with its own logo**: Claude's open questions in the workspace's terminals, with their answer buttons, above the Ask Claude composer (D128). Prompt…, @, and Tell Claude… open it.
  - **Which apps are open is kept in the log** by the canvas layout (`mozaic:canvas` 0.6.0, `arrange-sections`), one list for every workspace. The earlier "ask" and "question" sections read as the Claude app.
  - **Extensions add apps** with D117's sections. Of the mock's other apps, Scratch comes next, Updates comes with slice 5's attention signals, plan.md waits in the backlog, and the stack section is dropped.
- **D117 (slice 3):** **Extensions offer rail buttons, and settings arrange them.** An extension declares the buttons it offers. `settings.toml` says which appear, on which rail, and in what order, the way agent options are offered over ACP and switched in settings (D109). It's built when there's a second button, so the one button there now doesn't shape it.
  - **Built (slice 3), as a sidebar app:** an extension declares a `[[section]]` in its `mozaic.toml`, with an `id`, a `title`, an `icon` from Mozaic's set (wrench, server, list, bell; any other name shows the title's first letter), and the `query` that draws it. It becomes an app (D136) with its own button on the right rail.
  - **What a section shows is data, drawn by Mozaic** (D42): the query replies with a list of blocks from `mozaic:ui` (`wit/ui.wit`): a heading, text, a row with a status dot (ok, warn, bad, info, idle) and a detail, or an action button that sends the extension a request with its payload. An extension declares those shapes in its own WIT, and the daemon refuses to load an extension whose section query replies in any other shape, saying which section and query. A refused action shows its reason under the section.
  - **The query runs on** the stream the section names, by default the extension's package name. Windows ask the daemon for the offered sections with `list-sections` and ask again when an extension reloads.
  - **Arranged in settings (slice 3):** `left-rail`, `right-rail`, and `hidden-apps` in the canvas extension's settings say which rail each app's button sits on, in what order, and which are hidden. An app you haven't placed sits on its own side, after yours: Workspaces on the left, everything else on the right. Drag a button to arrange it (D140), or right-click it for Move up, Move down, Move to the other rail, and Hide from rail; right-click a rail for Rail buttons…, a dialog listing each rail's apps with ↑ ↓ and Left, Right, or Hidden, the way back for a hidden one. All of it saves to `settings.toml`.
  - **Not yet:** extension code in the window (`frontend.js`, D56).
- **D137 (slice 3):** **The extension builder is a list of features that help people make extensions.** `mozaic:devtools` adds it as a sidebar app with a wrench button. Each feature is one part of the app, and new ones join it there rather than becoming extensions of their own (D138).
  - **Installed:** every loaded extension, with its version, how many facts, requests, and queries it declares, whether it has settings, and the apps it adds, so you can see what's there to build on. It comes from the daemon's list of loaded extensions (D139).
  - **Build:** runs `build` (default `scripts/build-wasm`) in your `checkout` and shows how the last build went. A build reloads each extension that changed.
- **D140 (slice 3):** **Arrange things by dragging them, and both sidebars hold apps.**
  - **Rail buttons:** drag one up or down its rail, or across to the other rail. The drop is saved as the D117 settings, so the menu, the dialog, and `settings.toml` all show the same arrangement.
  - **Both sidebars:** each shows the open apps whose buttons are on its rail, top to bottom in the rail's order. The left sidebar is the workspaces tab's width while it holds only Workspaces, and the right sidebar's width once it holds another app.
  - **Workspaces is an app:** it has the left rail's button, and + in its header for a new workspace or one from a template. Whether it's open is kept in the log with the other open apps (D136), in place of a per-window setting.
  - **Workspaces:** drag one up or down the list, or right-click it for Move up and Move down. The order is kept in the log by the workspace extension (`mozaic:workspace` 0.6.0, `arrange-workspaces`), and a new workspace goes to the end.
  - **How a drag works:** pointer events, with the dragged item following the pointer as a lifted card and a line where it will land. A drag isn't a click, so dropping a rail button doesn't open or close its app, and dropping a workspace doesn't open it. Buttons still keep the terminal's focus when clicked.

- **D142 (slice 3):** **The title bar is a third rail, and a rail button either opens an app or does something.**
  - **The top rail** holds buttons at the title bar's right end, and buttons drag onto it, along it, and off it like the side rails. `top-rail` joins `left-rail` and `right-rail` in the canvas extension's settings, and the Rail buttons… dialog offers Left, Top, Right, or Hidden. An app whose button is on the top rail opens in the right sidebar.
  - **Action buttons** do one thing instead of opening an app. **Scratch** opens the scratch picker (D141), and **Explain tool calls** switches tool rows between plain words and the command itself, as the title bar's toggle did. Both start on the top rail.
  - Scratch is no longer a sidebar app.
## Consequences
- The panel contract can't assume a tiling tree: no assumptions about split ratios or neighbors.
- A default provider ships. It will probably be tiling plus fixed side rails and a top bar; the mock decides.

## Options considered
- **Fixed shell, pluggable center:** simpler, but keeps the chrome out of my control.
- **Core tiling + overlay API:** fastest, least flexible.

## Feedback log
- **Round 1, 2026-11-02.**
  > "God, I just really love the canvas… maybe having custom tiling settings that I can tune."
  - **The canvas is now the default layout.** Tiling is an action on the canvas, not a separate provider. Shift-click panels to select them, then tile them side by side, as a 2 × 2 grid, or as main + stack. "Back to loose" undoes it, and dragging a tiled panel pulls it loose.
  - Tiling settings, from a panel's ⋯ menu:
    - gap
    - main + stack split
    - snap to a grid while dragging
    - whether new panels open floating or tiled
  - Arrangements are saved per workspace.
  - The left rail and the right sidebar are independent show/hide toggles.
  - Open question: should a tiled group stay locked together as one unit, or come apart as soon as you move one panel?
- **Round 1, 2026-11-02: grouping in the rails.**
  > "NGL!! I really love this layout here. I'm hoping that there might be more ways of categorizing the left and right side bars."
  - This layout (canvas plus both rails) is now the favorite.
  - Left rail **Group** options: Active / shelf, Kind, State, Recency, Pinned first. Right-click a workspace to pin or unpin it.
  - Inbox **Group** options: Workspace, Source, Severity. Severity shows FYI updates in place.
  - Not mocked yet: sidebar sections that change with the current workspace.
  - Implication for core: rail grouping is provided by extensions (a sort/group function over flows), not hard-coded.
- **Round 1, 2026-11-02: infinite canvas, tabs, per-workspace views.**
  > "I'm imaging the 'loose work grid' as infinite space that I can scroll through, and navigate, and move stuff around, collapse… I'm also imaging this as it's own tab… maybe I want some different views?"
  - **Infinite canvas:**
    - drag empty space to pan
    - scroll to move; ⌘/Ctrl + scroll (or pinch) to zoom around the cursor
    - −/+ buttons and **Fit all**
    - a minimap showing the viewport
    - collapsing a panel shrinks it in place to a header chip with its status line
  - **Tabs:** ⤢ on any panel opens it as its own tab. The tab shows the full-size version, e.g. the shell with its Plain/Rich switch, or the whole Claude conversation. The view tab and panel tabs share one strip.
  - **Per-workspace home views:** Canvas, Tiles, List, and Focus (one big panel with the rest as cards). Each workspace remembers its view.
  - Open question: should a collapsed panel shrink in place (current) or tuck into a tray at the edge?
  - Implication for core: a workspace's "view" is a layout provider chosen per workspace. Panels must render at any size, from a chip to a full tab.
- **Round 1, 2026-11-02: tiling moves to tabs.**
  > "Lets just keep canvas and lists for this view. I would like the other tabs to be able to have this sort of tiling, but not this view."
  - The workspace view offers only **Canvas** and **List**. Tiles and Focus are removed.
  - The canvas no longer tiles. It stays loose, with no snap and no shift-select.
  - Open tabs can be tiled from **Tile tabs ▾**: one at a time, side by side, 2 × 2 grid, or main + stack. Tab tiling settings cover gap and split. Each pane has "Only this" and ×.
  - This supersedes the earlier "tiling as a canvas action" entry above. The open question about locked tiled groups no longer applies.
- **Round 1, 2026-11-02: one structure, two projections, with groups.**
  > "What's stopping the canvas and list view from being mutually exclusive?… some kind of parent structure here where, for example, the plan.md and claude files are connected to each other. There's a good opportunity here for grouping."
  - The Canvas / List switch is gone. A workspace is a small **tree of groups and panels**, shown two ways at once:
    - an **Outline** docked beside the canvas, like a layers panel (toggle in the frame header)
    - **frames** on the canvas
  - **Group frames:** drag a frame's header to move all its panels. ▾/▸ collapses the group to one header chip.
  - **Outline:** click a row to pan to that panel, highlight it, and expand its group if collapsed. Drag a row between groups to regroup it. **+ Group** makes a new group; ⊟ ungroups.
  - **Suggested groups** are offered, never forced. Example: "Group finance-ui shell with the stack console? They share a cwd and slot."
  - The starting group "1234 work" holds Claude · 1234 and plan.md.
  - Rule for now: a panel is in at most one group per workspace. Sharing across workspaces is the pool's job (ADR 0011).
  - Implication for core: a workspace's state is a tree (group → panels). Layout providers project it: canvas frames, an outline, and later anything else.
- **Round 1, 2026-11-02: one app frame.**
  > "Can we bake the 'workspaces' and 'layout & chrome' decisions together now?"
  - The Workspaces and Layout scenes are now one frame. The scene switcher has Workspaces, Terminal, and Agent.
  - **Left rail:**
    - Home
    - the grouping picker
    - workspaces, with the "looks done" suggestion inline
    - the wall link
  - **Center:**
    - Home: Grouped / Pool
    - the wall
    - a workspace page (panel cards + Add panel…)
    - or, for Finance UI, the canvas with outline, groups, and tabs
  - **Right sidebar:** unchanged.
  - The app opens on Home.
- **Round 1, 2026-11-02: outline placement and panel focus.**
  - > "Im liking this, but maybe tuck it in one of the side panels?"
    - The **Outline** is now a right-sidebar section, listed first by default. The frame's Outline button adds or removes that section.
  - > "If I zoom / move around, and my mouse is hovering one of the panels, it stops zooming / moving… the first click should only ever grab focus (or allow me to move the panel around)."
    - **Panels on the canvas are inert until focused.** Scroll and zoom over an unfocused panel move the canvas.
    - The first click focuses the panel, and dragging its body moves it.
    - A focused panel gets its content's clicks and scrolling.
    - Clicking empty canvas or pressing Esc releases focus.
  - The frame now has a fixed height, and each column scrolls on its own, so a tall sidebar no longer stretches the canvas.
- **Round 1, 2026-11-02: grouping is visual; the outline is gone.**
  > "If I command-click empty space, I want to be able to draw a box. That box can group together whatever panels that overlap it. Right clicking the empty space of a group gives me some drop downs to manage the group… if I can do it all visually, I don't really see a point in having the outline."
  - **⌘-drag on empty canvas** draws a box. Panels it overlaps become a new group and leave any group they were in. The name field opens right away.
  - **Right-click a group frame:** Rename (inline), Collapse or expand, **Unlink panels**. Unlink removes the group and leaves the panels where they are.
  - The suggested group now floats on the canvas above the panels it covers ("Group the stack console and finance-ui shell?").
  - The Outline section and its drag-between-rows are removed.
- **Round 1, 2026-11-02: every workspace is a canvas.**
  - > "I want the canvas view to be default here." (Forms UI)
    - **Every workspace now opens on its own canvas.** Each one remembers its panel positions, groups, tabs, and camera. The old card page is gone. **Add panel…** sits in the canvas header.
  - > "When I right-click a canvas, I want a dropdown to show… one of the options will be 'new panel'."
    - Right-clicking empty canvas offers **New panel · terminal / Claude / doc** (placed where you clicked), **Fit all**, and **Normalize sizes**.
  - > "I'd also like the chance to scale any of these… re-normalize the sizes again (which would auto-space everything out)."
    - Each panel has a resize handle in its bottom-right corner, and keeps its size when dragged.
    - **Normalize sizes** resets every size and re-flows the panels into two balanced columns, keeping each group's members together.
- **Round 1, 2026-11-03: the canvas is the anchor.**
  > "I am IN LOVE with this." (canvas)
  - The canvas is the core interaction to protect: free placement, groups, pan and zoom, right-click.
- **Round 1, 2026-11-03: double-click a title opens a tab.**
  > "If I double click a node's title, I expect it to open in a new tab."
  - Double-clicking a panel's title bar on the canvas opens it as a tab, or switches to its tab if it's already open.
- **Round 1, 2026-11-03: groups and sizes on the canvas.**
  > "the group colors should be different" · "normalize sizes shouldn't cause any visually overlapping things" · "A panel can only ever have at most one group" · "moving a panel shouldn't reset its sizing"
  - Each group gets its own color (never the workspace's), changeable from **Color ›** on the group's right-click menu.
  - Group frames wrap the panels' real rendered size.
  - Normalize sizes lays out whole groups as blocks, so nothing overlaps.
  - ⌘-drawing a box that touches a group adds the caught panels to it. A panel is in at most one group. Right-click a panel → **Unlink from <group>**; a group left with one panel dissolves.
  - Dragging a panel keeps its size.
- **Round 1, 2026-11-03: canvas has a List view; chrome trimmed.**
  > "I want this canvas to also have a list view" · "this 'save arrangement' button is sort of hard to wrap my head around" · "I want an icon that lets me hide/expand this"
  - **Canvas / List** switch in the workspace header. List rows sit under their groups in group color; double-click a name to rename, elsewhere to open as a tab; drag rows between groups to regroup.
  - Save arrangement is gone; the canvas saves itself. The rail/sidebar toggle bar is gone; each sidebar has its own icon to hide it, leaving a thin strip to bring it back.
- **Round 1 (late), 2026-11-03: sidebars and double-click.**
  > "I want an icon that lets me hide/expand this. same goes for the right side bar" · "I want to be able to double click to open the tab. only double clicking the name will rename it"
  - Each sidebar has a sidebar-icon button to hide it, leaving a thin strip to bring it back.
  - Everywhere (rail, pool list, canvas List view): double-clicking the name **text** renames; double-clicking anywhere else opens. Double-clicking a List view group header opens its panels as tabs.
- **Slice 3, 2026-11-10: D115, what slice 3 builds first.** Three options were offered: the canvas first with one workspace, workspaces first with a plain split grid, or both kept thin. Autumn chose both:
  > "c"
  - **Chosen over the canvas first,** which starts with the anchor interaction but can't hold a day of several projects.
  - **Chosen over workspaces first,** which matches cmux's shape soonest but builds a split grid the canvas would replace.
- **Slice 3, 2026-11-10: D116, rails on three sides.**
  > "I want rails on the left side, the right side, and the top side of the screens that all have different features. They are just small columns (or a row for the top) that has logos that can hold different programmable buttons that are ideally just logos or small toggles. The left little column (for right now) will just have a logo to open/close the workspaces tab on the left"
  - Where the top rail goes was asked: the title bar itself, or a thin row under it. Autumn chose the title bar ("a"), which costs the canvas no height. Each icon takes a little of the area that drags the window.
- **Slice 3, 2026-11-10: D117, what "programmable" means for rail buttons.** Three options were offered: extensions add them, you set them up in settings, or extensions offer them and settings arrange them. Autumn chose both:
  > "c"
  - **Chosen over extensions alone,** which lets an extension bring its buttons, but you couldn't move or hide one.
  - **Chosen over settings alone,** the simplest, but a button could only do what the app already knows, so extensions couldn't add any.
- **Slice 3 feel test, 2026-11-10: the canvas has to feel clean.**
  > "I want middle click to drag around. I dont like the accelerated scrolling. scrolling is a bit jittery sometimes. it just doesn't feel clean. the canvas isnt something I'd use it :( do better please." · "the "fit all" button is extremely messy" · "sometimes scrolling jumps up and down"
  - **Middle-drag pans** from anywhere on the canvas, over panels too, and the browser's middle-click autoscroll is off.
  - **The wheel moves a steady distance:** each event pans at most 40 px, or zooms at most one step, so a fast spin no longer accelerates.
  - **No more jumps or jitter:** the camera now lives outside React while it moves and is drawn once per frame. Before, every wheel event re-rendered every panel, and events that arrived between renders started from a stale camera, so they overwrote each other and the canvas jumped back and forth. Panels re-render once the camera settles, which is also when terminal text is redrawn sharp at the new zoom.
  - **The zoom controls moved from a box floating in the canvas to the tab strip:** −, the percent (click it for 100%), +, and a Fit icon.
  - Double-clicking a title already opens the panel as a tab. The window that tried it predated tabs.
- **Slice 3, 2026-11-10: D120, doc panels and a text editor.**
  > "the doc panels are nice, but TBH I want just a general text editor (and the doc panels are something I really like too)"
  - Three options were offered: one file panel with Read and Edit views, separate Doc and Editor panel types, or only the editor with a Markdown preview inside it. Autumn asked "why not a switch?", then settled where the switch goes:
    > "not on every file, just ones that make sense"
  - **Chosen over two panel types,** where editing a doc you're reading means a second panel kept in step.
  - **Chosen over the editor alone with a preview inside,** which loses the doc as its own clean reading panel.
- **Slice 3 feel test, 2026-11-10: focus, stacking, and the switch.**
  > "the location of the right click is off. if I focus on node, I want the window to draw over all the other nodes (it's also weirdly moving the canvas to the top? its still not intuitive). I imagined the switcher also existing somewhere as im viewing the file."
  - **The jump and the misplaced menu had one cause.** A terminal's hidden input was placed with `position: fixed` in screen coordinates. Inside the canvas's transformed layer, fixed positioning is measured from that layer, so the input landed somewhere else, and focusing it made the browser scroll the canvas to reveal it. That shifted the whole canvas, and with it the right-click menu. The input now sits inside its own grid, every focus passes `preventScroll`, and the canvas undoes any scroll on itself or a panel.
  - **A focused panel draws above the others.** The most recently focused stays on top, then the one before it, and so on.
  - **A file open as a single tab shows its Read/Edit switch in the tab strip,** where the zoom controls sit on the canvas. Tiled panes keep it in their headers.
- **Slice 3, 2026-11-10: D122, groups next.** Four options were offered for what to build next: adding a panel from another workspace, groups, Home, or images in Markdown. Groups came recommended because they change what a workspace stores, and Home, the outline, and the pool graph all read that shape. Autumn chose them:
  > "b"
  - The mock settled how they look and work, so they were built as it has them, without further questions.
- **Slice 3, 2026-11-10: the list, following the mock over round 1.** Round 1 above put an outline beside the canvas and dropped the Canvas / List switch. The mock has since gone back to the switch, with List as a view of its own, so it was built the mock's way.
- **Slice 3 feel test, 2026-11-10: a group comes forward.**
  > "I want focusing on a group to put all the tabs up front as well"
  - Read as the group's panels on the canvas: clicking or dragging its header, or expanding it, now stacks all of them above the rest.
- **Slice 3 feel test, 2026-11-10: the editor's selection.**
  > "the selection color here is sooo difficult to read btw"
  - CodeMirror's dark base theme colors a focused selection `#233` with a more specific selector than the editor's own, so the editor's color only showed when it wasn't focused. The editor now matches that selector and uses a lavender tint (`--selection`), clearly apart from the current-line highlight.
- **Slice 3, 2026-11-11: D128, the right sidebar.** D127 left a sidebar open as a third place for the prompt box. Asked whether to build the mock's right sidebar next, with Ask Claude as its first section, or leave it for later, with building it recommended, Autumn said:
  > "continue"
  - Built as recommended. Choosing where the box goes became the third `prompt-box` value rather than a question, following "settings settings settings!" (D127).
- **Slice 3 feel test, 2026-11-11: the view controls float, fixed in place.**
  > "these controls look messy. it's too much. Canvas/list toggle I want showing at the top left screen. The zooming can show at the top left as well. I just don't want those hovering controls to be movable." · "nvm I want this in the bottom right corner"
  - **Canvas | List floats at the top left of the workspace, and the zoom controls at the bottom right of the canvas.** Neither moves with the canvas or can be dragged. The tab strip keeps only tabs and a single file tab's tools.
  - The "⌘-drag empty canvas to group panels" hint became the Canvas button's tooltip.
- **Slice 3 feel test, 2026-11-11: D133, a panel's actions.**
  > "I want 3 vertical lines on panels for certain actions. I want one of those actions to be "collapse" where it only shows the title bar in the canvas view. some actions will make sense in certain screens though"
  - Read "3 vertical lines" as ⋮, the mock's button for a block's actions, and filled it with the mock's canvas panel menu.
- **Slice 3, 2026-11-11: D134, images in a doc.** Two options were offered for how a rendered doc loads a local image, with the daemon recommended. Autumn said:
  > "a"
  - **Chosen over a `mozaic-file://` protocol served by the window's main process,** the simplest and fastest, with plain `<img>` tags, but the window would read files itself, and files in a container or VM would need another route later.
- **Slice 3, 2026-11-11: D135, suggested groups next.** Three options were offered for what to build next: suggested groups, more sidebar sections, or extension rail buttons, with suggested groups recommended as small and built on groups and links that already exist. Autumn said:
  > "a"
  - Built as the mock has it, a pill with Group and Not now. The mock's reason, "Same cwd and slot", became the two kinds of belonging Mozaic can see today, and turning suggestions off became a setting.
- **Slice 3 feel test, 2026-11-11: a file tab's tools.**
  > "this visually doesnt look good"
  - "This" was a file tab's **@** beside its Read / Edit switch. The **@** was a bare accent glyph and the switch a bordered box of another height. Now both are 22–24 px tall: **@** is a quiet square button, and every view switch (Read / Edit, Canvas | List, the Panel types choices) is a dark track with the chosen side raised.
- **Slice 3, 2026-11-11: D136, where the sidebar's arrangement is kept.** Autumn asked to keep building the remaining items and to be asked only infrastructure questions:
  > "just keep going with these. only ask me infrastructure questions, I dont want to keep planning on what feature is implemented next"
  - Three places were offered for the sidebar's sections: the log, kept by the canvas layout extension (recommended); `settings.toml`; or the window alone. Autumn said:
    > "a"
  - **Chosen over `settings.toml`,** which is hand-editable and kept with dotfiles, but a workspace's sections would be keyed by its name and lost on a rename, and the file would be rewritten on every rearrangement.
  - **Chosen over the window alone,** the simplest, but the sections wouldn't travel with the workspace.
- **Slice 3 feel test, 2026-11-11: no Global versus workspace sidebars.**
  > "side note, i dont want this whole "global" / "local" thing. I just want extensions to be able to add stuff to these side bars"
  - The Global | workspace switch, and with it each workspace's own list and Start from the global sections, came out a few minutes after it went in. The mock had both; Autumn's word wins over the mock.
  - "These side bars" were the thin rails, so extensions adding to them is D117, next.
- **Slice 3, 2026-11-11: D117 built, extensions add sections to the sidebar.** After "I just want extensions to be able to add stuff to these side bars", three options were offered for what an extension's rail button does: open a sidebar section the extension describes as data, which Mozaic draws (recommended); run the extension's own window code (`frontend.js`); or just send the extension a request. Autumn said:
  > "a"
  - **Chosen over `frontend.js`,** which could show anything but is a large build first, and has extension authors writing TypeScript beside Rust.
  - **Chosen over a request alone,** the smallest, but it can't show anything in the sidebar.
  - **Settled when built:** an extension declares the section's shapes in its own WIT rather than using `mozaic:ui`'s types directly, since a query reply naming another package's types isn't something the generator does yet. The daemon's load-time check keeps the two the same.
- **Slice 3, 2026-11-11: D137, an extension builder.**
  > "side note: would love an extention builder extension that adds some dev tool settings / functionality, etc."
  - Built as the first real section, in place of a throwaway fixture: building extensions from the sidebar, with its checkout and command as settings. More dev tools can join it there.
- **Slice 3, 2026-11-11: D137 is a list of developer features.**
  > "the "extention builder" btw is a list of extensions to help developers create their own btw"
  > "or like, its a list of features to help extensions be created / developed, etc."
  - The installed extensions came first, above Build. Listing them needed an extension to see the others, which was asked as an infrastructure question (D139, ADR 0021).
  - Its rows put each detail on its own line under the name, since the sidebar is too narrow for both on one line.
- **Slice 3 feel test, 2026-11-11: apps, not sections.**
  > "I don't want "sections" here. I want claude to be its own logo, and I would love to be able to have several "side bar" applications open where it just scrolls between them, etc."
  - Ask Claude and Claude's question became one Claude app with Claude's logo. **+ Add section** and the ↑ ↓ arrows went: a rail button opens and closes each app, and open apps stack in a column that scrolls between them. The sidebar's own button went too, since the sidebar now shows whenever an app is open.
  - The manifest key and the request keep the name `section`, which no one sees in the app.
- **Slice 3, 2026-11-11: D140, drag to arrange.**
  > "I would love if more things could be drag and drop. like the workspace, the side rails, etc. keep in mind the left side bar should ALSO have this same treatment"
  - Rail buttons and workspaces drag; the left sidebar holds apps the way the right one does, with Workspaces as one of them.
  - **Decided without a question:** the workspace order lives in the log, in the workspace extension, as D136 put the open apps there; and which rail a button sits on is a setting, as D117 already said.
  - **Built with pointer events rather than the browser's drag and drop,** since a rail button cancels its mouse-down to keep the terminal's focus (as 11 other buttons do), and that cancels a browser drag before it starts.
  - Each sidebar's apps follow their rail's order rather than the order they were opened, so a dragged button and its app move together.
  - Workspaces was open by default in each window before; a window that already had apps open shows it closed once, until its button is clicked.
- **Slice 3, 2026-11-11: the mock's other sidebar apps.** Before building them, Autumn asked to be walked through each one first:
  > "woah, walk me through these first to see if I even want them"
  - **Scratch, kept** ("keep"): `` ` `` opens a throwaway box for a shell command, a quick Claude question, a note, or an HTTP call, gone on Esc and kept as a panel with ⇧⏎; extensions add kinds.
  - **plan.md, later** ("meh, later"): Claude's to-do list with finished steps checked off. In the backlog.
  - **Updates, kept** ("keep"): a quiet feed of things that finished, the calm half of slice 5's attention signals, so it's built with them.
  - **Stack, dropped** ("drop"): the local stack's services, which checkout each runs from, and one-click fixes.
- **Slice 3 feel test, 2026-11-11: D142, a rail in the title bar.** Pointing at the title bar:
  > "I want a rail here, and I want the "scratch" rail to just *open* the scratch window. no weird panel nonsense."
  - The title bar became the top rail, and Scratch became a button that opens the picker, not a sidebar app. The Explain toggle that sat there became a movable action button beside it.
  - An app dragged onto the top rail opens in the right sidebar, decided without a question, since the top rail has no sidebar of its own.
- **Release 1, 2026-11-13: sections use `mozaic:ui`'s own types.** The generator now takes another package's types from that package's generated crate (`mozaic_ui::Block`), and the daemon finds shared packages in Mozaic's `wit/` folder when it loads an extension, so `mozaic:devtools` replies with `use mozaic:ui/section@0.1.0.{block}` instead of a copy of the shapes. The load-time check stays, for extensions that still describe the shapes themselves.
- **Release 1, 2026-11-16: the installed list moves from the Extension builder to the catalog's Extensions app.** Release 1's plan had the Extension builder become "Extensions". Building it showed the job of knowing what's installed already belongs to `mozaic:catalog` (D138), and the builder only held a copy of the list because a fold can't read another package. So the catalog draws its own Extensions app (a list, then a page per extension), and the Extension builder keeps Build and later Customize and New extension. The builder no longer hears the catalog, which ends one of the audit's hard dependencies.
