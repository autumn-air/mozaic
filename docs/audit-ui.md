# UI audit

Walked on 2026-11-23 for [Release 1](release-1.md)'s slice 7. Three newcomers, fresh Claude agents that knew nothing of Mozaic, each took three workflows through an isolated copy of the app, driving it over the Chrome DevTools Protocol, and wrote down what surprised them. Where a synthetic key press couldn't reach the app (menu shortcuts, Tab, arrow keys), the finding was checked against the code instead. Nothing was signed in, so Claude was walked up to asking, not through a turn.

Each finding has a severity: **blocks** (can't get it done, or loses work), **confuses** (gets done, but a newcomer stumbles), or **polish**. **Fix in** names the slice 7 item that owns it: **Workflows** (fixed with this walk-through), **Familiar** (friendly and familiar), **Input** (standard input), **Tunable**, **Shared** (shared pieces), or **Later** (after Release 1, in `backlog.md`).

## Across the app

These came up in more than one workflow, so each is fixed once rather than where it was seen.

### Keyboard and focus

| Finding | Severity | Fix in |
|---|---|---|
| Mozaic has no app menu of its own, so Electron's default one runs: ⌘W closes the whole window, which quits Mozaic. A Mac user closing a panel loses the app. ⌘T, ⌘N, ⌘1–9, and ⌘⇧T mean nothing. | blocks | Workflows |
| Focus falls to the page after creating a workspace, opening a scratch, opening a panel as a tab, closing a menu, and closing Settings, so the next thing typed is lost. A new panel opens off screen and doesn't take focus. | confuses | Input |
| Popups don't take focus: the Extensions dialog, the Inbox, and a command's ⋮ menu leave it where it was, so arrows and Return don't reach them. | confuses | Input |
| A panel's ⋮ menu on the canvas can't be used from the keyboard, and Escape doesn't close it, while the New workspace, port chip, This Mac, and workspace menus can. Two menu implementations. | blocks (keyboard) | Shared |
| Escape backs out of the Settings and Extensions dialogs and the Inbox, but not the Updates and What's new sidebars, a panel's ⋮ menu, or a Shell scratch once its shell has focus (whose header still says "Dismiss Esc"). | confuses | Input |
| The Files tree ignores the arrow keys; you Tab through every row. | confuses | Input |
| Panels move and resize only by mouse; the resize handle can't be focused and has no label. | confuses | Input |
| Closing a panel can't be undone (⌘Z does nothing), while closing a workspace asks in a native sheet that freezes the window until answered. | confuses | Familiar |

### One job, two ways

| Finding | Severity | Fix in |
|---|---|---|
| The Canvas/List switch (two pressed buttons) sits under a tab strip whose first tab is also called Canvas, and renames itself List. | confuses | Familiar |
| "Open as a tab" (the panel's ⤢ button) and "Open as tab" (its ⋮ menu); a port chip's "Open … in a panel" opens a tab when the terminal is a tab. | polish | Familiar |
| ⌘F searches output in a bar ("No matches", "1 of 1"); `?` at an empty prompt searches commands and prompts in the prompt ("2 of 4 match"). Nothing says which is which. | confuses | Familiar |
| Themes are picked in ⌘P → Themes, and typed as an id in Settings → Canvas (Theme, Light theme, Dark theme). | confuses | Tunable |
| Stopping a server from its chip shows a red "exit 143"; Ctrl-C shows a yellow "interrupted", though Settings says the two are treated alike. Chapter headers count stopped commands as failed ("4 commands, 3 failed" with one failure). | confuses | Workflows |
| Confirmations come three ways: in the panel header (unsaved changes), a native sheet (Close workspace…, Reset…, with Cancel/OK), and none (closing a running terminal). | confuses | Shared |
| Rail apps open four ways: Extensions as a dialog, the Extension builder as a panel, Updates and What's new as sidebars that stack over the canvas, the Inbox as a popover. | confuses | Familiar |
| What notifies you is set in three tabs: Attention (Notify, Bounce dock), Terminal (Announce after, Announce interrupted), and Agent (Announce after). Presets are "Attention: Do not disturb" in ⌘P and "Do not disturb" in Settings. | confuses | Tunable |
| "Claude" in the palette and the Ask panel, "the agent" in a command's menu ("Ask the agent: What does this mean?") and in Settings. | confuses | Familiar |

### Names and jargon

| Finding | Severity | Fix in |
|---|---|---|
| Two terminals, their group, and the tab are all "home"; List rows read "PANEL home" for every kind of panel. | confuses | Familiar |
| A scratch's header shows `mozaic:scratch`, an extension id. | confuses | Familiar |
| Settings → Mozaic shows "Fold budgets" with a bare `{}`; Scratch's "Warm spare"; a tiled tab's "Only this". | confuses | Familiar |
| An extension's page reads in WIT terms (Source shows records, "Needs it", "reactor", "What you can build on"), and git's Log shows `fatal: not a git repository` for folders that simply aren't repos. | confuses | Familiar |
| Settings tabs are extension names in alphabetical order, so the theme is under Canvas and the notes file under File, not Scratch. | confuses | Tunable |
| Errors quote with backticks and give no rule ("`Bad Name` isn't an extension's folder name"); "No matches." and "No settings match." suggest nothing. | polish | Familiar; backticks in Shared |

### What's happening

| Finding | Severity | Fix in |
|---|---|---|
| A running command doesn't show in the stream: no entry, no time, no Stop, until it ends. A long one swaps the stream for raw scrollback, and the server's finished block then repeats earlier commands. | confuses | Workflows |
| Unsaved edits don't show (no dot, nothing in the header), ⌘S saves silently, and closing with unsaved edits offers Close or Cancel but no Save, hiding the file name while it asks. | blocks (loses work) | Workflows |
| Customize… builds and opens a workspace with the Extensions dialog still on top and nothing saying so; New extension… shows nothing for about 3 s. | confuses | Workflows |
| Nothing says whether Claude is installed or signed in before you ask. | confuses | Familiar |
| A web panel has no loading state, and its address can't be edited or selected. | confuses | Later |
| A preset shows no sign that it's in effect, and your own can't be renamed or deleted. | confuses | Tunable |

### VoiceOver

| Finding | Severity | Fix in |
|---|---|---|
| Every panel's buttons share labels ("Close", "Open as a tab", "Panel actions", "Tell Claude…"), so three panels read as three "Close". What's new has 13 "Show me" buttons. | confuses | Input |
| The Read/Edit switch and Settings' dropdowns have no name or state; the palette's field doesn't point at the highlighted row (`aria-activedescendant`). | confuses | Input |
| Menu items that act are announced as radio buttons (`menuitemradio`); the ▾ glyphs are read aloud; a command's success is a ✓ icon alone; the page behind Settings isn't inert. | polish | Input |

## By workflow

### Open and arrange a workspace

| Finding | Severity | Fix in |
|---|---|---|
| "+ New workspace ▾" opens a menu with one item, "New workspace…"; templates are only in ⌘P and a workspace's right-click menu. | confuses | Familiar |
| The group offer ("Group the 2 home panels? Same folder.") comes after the second panel, says nothing of what grouping does, has no timeout, and names the group "home" too. | confuses | Familiar |
| Fit all panels leaves a third of the view empty at 34%, and zoom animates for two seconds. | polish | Later |
| Panels can't be renamed. | polish | Tunable |
| What's new shows a badge of 48 on a fresh profile. | polish | Familiar |

### Run commands and read their output

| Finding | Severity | Fix in |
|---|---|---|
| A 200-line output opens in full, and older commands close themselves ("latest three open") without saying so. | confuses | Later |
| ⌘F found "hello" in a closed command's output but not "19" in the same block. | confuses | Later |
| Typing `?` at a prompt with text types a "?". | polish | Later |
| The folder repeats on every command and pushes the status off a narrow panel. | polish | Familiar |

### Docker terminals and servers

| Finding | Severity | Fix in |
|---|---|---|
| Docker is offered only in the This Mac chip ("Docker / This folder in its own container"), with no word that its first use pulls an image. Its settings are under Containers; Terminal has none. | confuses | Familiar |
| Containers says "Rebuild a container to apply" with no Rebuild anywhere; Folders takes a typed path with no picker. | confuses | Later |

### Open, edit, and search files

| Finding | Severity | Fix in |
|---|---|---|
| ⌘P → Open a file… jumps straight to the system picker; there's no field to type a path. | confuses | Later |
| After the find bar closes, its highlights stay in the editor. | polish | Familiar |
| The Files root is an unlabeled pill with a long path, and nothing says it switches folders. | confuses | Familiar |

### Scratches and the palette

| Finding | Severity | Fix in |
|---|---|---|
| Escape throws away a typed note with no question and no undo. | blocks (loses work) | Workflows |
| Scratches are found only in ⌘P. | confuses | Familiar |
| The palette's footer, "⇧⏎ keeps a scratch as a panel, or opens a panel as a tab", gives two meanings in one line. | confuses | Familiar |
| Keep in Main makes a panel called "home" that lands off screen and starts a group offer. | confuses | Familiar |

### Settings and presets

| Finding | Severity | Fix in |
|---|---|---|
| Save as preset… with no name returns silently; a saved preset keeps every value, defaults included. | polish | Tunable |
| An empty text setting doesn't show what it falls back to (Provider). | polish | Familiar |

### Extensions, Customize, and building an extension

| Finding | Severity | Fix in |
|---|---|---|
| New extension…'s field is too narrow for its placeholder, has no Create or Cancel, and closes on a bad name. | confuses | Workflows |
| After Reset…, the "Extension: git" workspace stays, pointing at a folder in the Trash. | confuses | Workflows |
| The builder's rows "Extensions · Not built from here yet", "Build extensions", and "Your extensions" read alike; a new extension's rail button gets a generic icon and a title-cased name. | confuses | Familiar |
| A build problem shows its absolute path twice. | polish | Familiar |
| A new extension of yours can't be removed from the builder. | polish | Later |

### Notifications, the Inbox, and Updates

| Finding | Severity | Fix in |
|---|---|---|
| After you go to a failed command's panel, the Inbox says "Nothing needs you… 1 more is already showing" while the bell and the workspace still count 1. | confuses | Workflows |
| No snooze, and no muting a workspace or a command from the Inbox. | polish | Later |

### Ask Claude

| Finding | Severity | Fix in |
|---|---|---|
| Nothing in a terminal hints that `@` asks Claude; `@` looks like any other character. | confuses | Familiar |
| The ⚡ "Explain tool calls in plain words" button doesn't say what it is. | polish | Familiar |

## What worked

Kept as they are, and the pattern to follow where others differ:

- ⌘P is fast, grouped, and explains its keys in one line; the Ask Claude scratch explains itself and shows its shortcuts.
- A command's status is clear when it ends: ✓, a red "exit 1", a yellow "interrupted" with its ^C, and how long it took.
- The find bar's Escape returns focus where it was.
- A server is noticed without setup, and its chip opens or stops it.
- Closing a workspace says exactly what stops.
- Settings explains every row in a sentence, marks what you changed, and offers Reset per row.
- A failed command in the Inbox names the command, how long it ran, and its exit code, and its Dismiss is labeled with all three.
- A build problem shows its file, line, and column with Open.
- The guide a copy or a new extension gets explains the upstream rule plainly, and Reset says exactly what happens.

## Fixed with the walk-through

What **Workflows** fixed (D243), each checked in an isolated window:

1. Mozaic has its own menu: ⌘W closes the open dialog or scratch, else the tab you're on, else the panel you're in, asking first as × does; ⇧⌘W closes the window.
2. A note scratch dismissed with Escape or ⌘W keeps its text for the next one.
3. An edited file shows a dot beside its name, ⌘S says Saved, and closing it offers Save, Don't save, or Cancel with the file's name still shown.
4. A running command shows at the end of the stream with its time ticking and Stop (⌘.), which sends Ctrl-C.
5. A command stopped from its chip reads interrupted, like Ctrl-C, and chapters count stopped commands apart from failed ones.
6. Buttons say Working… while their request runs; an ask that fails reopens with what you typed; a bad extension name says the rule; an app dialog closes when Customize… or New extension… takes you to their workspace.
7. Reset… closes the copy's workspace when it holds only what Customize… put there.
8. The Inbox lists what's already showing in front of you under its own heading, so it agrees with the counts.

What **Familiar** fixed (D244), checked in an isolated window where it shows:

1. Panels with one name are numbered in the order they opened (home, home 2), and rows and chips are tagged by kind (Terminal, File, Web page) instead of PANEL.
2. A workspace's first tab is Overview; tiling is Tab layout… in both places; a tiled tab's button is Show alone; the ⋮ menu says Open as a tab; a server chip says Open … in Mozaic.
3. ⌘F's field says Find in output or Find in this file, `?` says Search commands and prompts, both count "2 of 9", and an empty prompt says what `@` and `?` do when the line has room.
4. A pencil beside ⌘P opens the palette on scratches, and Escape there shows everything; the footer gives ⇧⏎'s meaning for the highlighted row; "Nothing matches" and "No settings match" say what to try.
5. Settings → Agent → Provider lists each provider with how it is (Claude · ready, or why not) after Automatic; the agent names Claude once it knows of it, ready or not.
6. A fresh profile has no What's new badge; with no templates yet, New workspace offers saving the open one as the first; the group offer says what a group does.
7. An extension's page says What others can use, Interface (WIT), Needs it to work, and what it prints; git keeps "not a git repository" out of its Log; Docker's entry says it may download an image first.
8. Settings shows Extension budgets with None set; the builder says Mozaic's own extensions, From this checkout, and Build them; a new extension's rail button is the extension icon; a build problem's path is relative; the explain toggle says it's Claude's; the Files folder pick has a label; the zoom level says it goes back to 100%; the editor's matches of a selection no longer look like find results.

Kept, with reasons: closing a panel asks when something would be lost rather than offering undo, as Mac apps do; rail apps open where they fit and move from their button (D175), with Escape for sidebars in **Input**; Warm spare keeps its name, since renaming the key would break settings.toml files; a command's folder already shows only when it isn't the shell's, except in Detailed.

What **Input** fixed (D245), checked in an isolated window:

1. The menu bar has New Workspace… (⌘N), New Terminal (⌘T), Workspace 1–9 (⌘1–⌘9), Next and Previous Tab (⌘⇧] and ⌘⇧[), Next and Previous Panel (⌃Tab and ⌃⇧Tab), and Move Panel and Make Panel Wider, Narrower, Taller, or Shorter (⌥⌘ and ⌥⌘⇧ arrows).
2. Focus lands in what you open (a new workspace's or tab's terminal, a new panel, which is also brought into view, a dialog, the Inbox, a menu) and returns where it was, or to the panel in front, when it closes; leaving a tab for Overview selects its panel.
3. Every menu, the panel ⋮ menu and a command's among them, takes the arrows, Home and End, Return, and Escape; menus that act announce their items as menu items.
4. The Files tree is one tab stop and moves with the arrow keys; a panel's resize corner is a labeled button the arrows resize.
5. Dialogs have Done and make the page behind them inert; Escape in a sidebar returns to your panel; a Shell scratch keeps Escape for the shell and dismisses with ⌘W.
6. VoiceOver hears each panel's and tab's buttons with its name, What's new's Show me with its feature, dropdowns with their setting, the palette's highlighted row, and ✓ as succeeded; CSS carets are silent. The Read/Edit switch already had a name and state.

What **Tunable** fixed (D246), checked in an isolated window:

1. Settings' tabs say what they hold (Appearance and layout, Terminal, Claude, Notifications, Files and notes, …) and sort by use, with Shortcuts and Mozaic last; the theme rows are menus of installed themes.
2. Notifications shows Terminal's and Claude's announce settings beside its own, and the palette names presets as Settings does, with their tab.
3. Settings → Shortcuts changes any menu command's keys.
4. A preset in effect reads in use; yours rename or move to the Trash; Save as preset… without a name keeps asking.
5. A panel's ⋮ menu → Rename… names it wherever it shows.

Kept: a preset of yours keeps every value as it stood, defaults included, so applying it restores those settings exactly.

What **Shared** fixed (D247), checked in an isolated window:

1. Every confirmation is one in-app alert with buttons named for what they do: closing a panel with something running, closing an edited file (Save, Don't Save, Cancel), closing a workspace, and every kit button with a question, in place of the native Cancel/OK box and the panel header's inline question.
2. Every menu is one `MenuBox`: dropdowns, a command's ⋮, a panel's ⋮, the canvas and group menus, and Tab layout place, close, and take the keyboard alike. The text-selection menu stays apart because it mustn't take focus from the text.
3. Every inline field (renames and asks) is one `NameField`, and every problem line one `Problem`, with backticked words as code.

