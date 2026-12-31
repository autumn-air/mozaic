# Blocks an app can draw

This page is made from Mozaic's [`wit/ui.wit`](../../wit/ui.wit), so don't edit it by hand: change the doc comments there, then run `UPDATE_GOLDEN=1 cargo test -p mozaic-ui-shapes`.

What an app or a panel shows is the list of blocks its query answers, from the `section` interface of `ui.wit`: `mozaic_ui::Block` in Rust, where you [build a block's record](reference.md#layer-3-reactors-when-it-has-to-do-something) with `..Default::default()` after the fields you set. They're written here as a sketch writes them, in JSON, such as `{ "code": { "text": "fn main() {}", "language": "rust" } }`, and named as `ui.wit` names them. `mozaic guide blocks <name>…` prints the ones you name. The [reference](reference.md#blocks-an-app-can-draw) says how an app uses them.

[`heading`](#heading) · [`text`](#text) · [`markdown`](#markdown) · [`code`](#code) · [`row`](#row) · [`action`](#action) · [`back`](#back) · [`primary`](#primary) · [`filter`](#filter) · [`split`](#split) · [`header`](#header) · [`banner`](#banner) · [`facts`](#facts) · [`ask`](#ask) · [`listing`](#listing) · [`tree`](#tree) · [`file-tree`](#file-tree) · [`choice`](#choice) · [`form`](#form) · [`menu`](#menu) · [`tabs`](#tabs) · [`editor`](#editor) · [`table`](#table) · [`output`](#output) · [`terminal`](#terminal) · [`prose`](#prose) · [`diff`](#diff) · [`steps`](#steps) · [`toggle`](#toggle) · [`picks`](#picks) · [`meter`](#meter) · [`graph`](#graph) · [`board`](#board) · [`activity`](#activity) · [`web`](#web) · [`pages`](#pages) · [`stored`](#stored) · [`made`](#made) · [`popover`](#popover) · [`include`](#include) · [`progress`](#progress) · [`image`](#image) · [`opened`](#opened) · [`headline`](#headline) · [`card`](#card) · [`event`](#event) · [`bar`](#bar) · [`checklist`](#checklist) · [`section`](#section) · [`empty`](#empty) · [`code-places`](#code-places) · [`stats`](#stats) · [`excerpt`](#excerpt) · [`group`](#group) · [`options`](#options) · [`caption`](#caption) · [`chart`](#chart) · [`shortcut`](#shortcut) · [`breadcrumbs`](#breadcrumbs) · [`conflict`](#conflict)

## Blocks

### `heading`

`{ "heading": … }`, holding text.

### `text`

`{ "text": … }`, holding text.

### `markdown`

Text in Markdown: emphasis, `code`, lists, fenced code, and links, which open in your browser.

`{ "markdown": … }`, holding text.

### `code`

Code shown as it is, colored when Mozaic knows its language.

`{ "code": { … } }`, with:

- `text` (text)
- `language` (text, optional): Its language, such as `rust`, `toml`, or `wit`; for a diff, `diff` and then the language of the code in it, such as `diff typescript`, so its lines are colored as that code.

### `row`

`{ "row": { … } }`, with:

- `tone` (one of `ok`, `warn`, `bad`, `info`, `idle`, optional)
- `label` (text)
- `detail` (text, optional)
- `panel` (text, optional): A panel the row is about: the window shows its name and opens it when clicked.
- `at` (a whole number, optional): A moment, in milliseconds since 1970, which the window says as the time of day in your time zone, such as 14:32, after the label.

### `action`

A button, which sends its request. To offer Undo afterwards, answer the request with a record whose `undo` field holds `label`, what was done; `request` and `payload`, what Undo sends; and optionally `seconds`, how long the notice stays.

`{ "action": { … } }`, with:

- `label` (text)
- `request` (text)
- `payload` (text)
- `strm` (text, optional): The stream the request goes to, when it isn't the app's own, such as the terminal an agent is waiting in.
- `confirm` (text, optional): A question the window asks first, such as whether to move something to the Trash; the request goes only if you say yes. The window asks it in an alert: the question is the title, any sentences after it say what happens, and a button named for the action sits beside Cancel.
- `emphasis` (one of `primary`, `secondary`, `quiet`, `danger`, optional): Drawn in this emphasis. Left out, an `action` is secondary and a `primary` is primary.
- `icon` (text, optional): A named icon from Mozaic's set, drawn before the label: add, bell, bolt, box, branch, check, claude, copy, diagram, explain, file, flag, folder, globe, image, list, puzzle, send, server, sidebar, sketch, sliders, sparkle, terminal, update, or wrench. Any other name draws none.
- `hint` (text, optional): Said when you hover over or focus the button, such as the full words of a short label.

### `back`

A link back to where the page came from, such as an extension's page back to the list of them. The window draws it with ‹, and the mouse's back button follows it.

`{ "back": { … } }`, with the fields of `action` above.

### `primary`

The page's main button, drawn filled, such as Customize… on a shipped extension's page. A page has one at most.

`{ "primary": { … } }`, with the fields of `action` above.

### `filter`

Search and chips that narrow the listings after it.

A search field and chips over the listings after it in the app. Typing keeps the rows whose label or detail has the text; a chip keeps the rows tagged with it. The window counts each chip's rows and adds All. It draws the chips as one Show dropdown, or in a row as the Filter style setting says, and draws neither when there's no choice besides All.

`{ "filter": { … } }`, with:

- `placeholder` (text)
- `chips` (a list of `filter-chip`)
- `current` (text, optional): The label of a chip that sends a request and is the one in force, shown as the picked choice in place of All, which is then left out.

### `split`

Splits an app into a list and a detail: the blocks before it are the list, and the blocks after it the detail beside it. In a panel or sidebar 480 points wide or narrower they take turns, the detail showing while `chosen`, and the detail's `back` block, hidden while the list is beside it, leads back to the list. A list that holds a `board` fills the width instead: the detail, only while it has blocks, is 400 points wide beside it once the split is 860 points wide, takes turns with it below that, and shows its `back` at every width.

`{ "split": { … } }`, with:

- `chosen` (true or false): Whether the detail shows something picked from the list.

### `header`

The top of a page: an icon or letters, a title, what it is, badges, and at most two buttons, the first `primary`, with the rest under ⋯.

`{ "header": { … } }`, with:

- `title` (text)
- `subtitle` (text, optional): What it is, under the title, such as Core or Your copy of the core git.
- `description` (text, optional)
- `glyph` (text, optional): Letters shown in a tile of `color`, when there's no `icon`.
- `color` (text, optional)
- `icon` (text, optional): A named icon, as a section's.
- `badges` (a list of `badge`)
- `primary` (an `action`, optional)
- `actions` (a list of `action`)
- `menu` (a list of `entry`): What ⋯ offers.
- `rename` (an `asked`, optional): Makes the title editable: a pencil shows beside it when you point at it, or tab to it, and opens a box holding the title. Enter or leaving the box sends the request with the new title as `field` in its payload, and Esc puts the title back.

### `banner`

A line across a page about something that needs you, such as tests that failed, with what fixes it.

`{ "banner": { … } }`, with:

- `tone` (one of `ok`, `warn`, `bad`, `info`, `idle`)
- `title` (text)
- `detail` (text, optional)
- `output` (text, optional): Text shown as it is, such as the first lines of a failure.
- `primary` (an `action`, optional)
- `actions` (a list of `action`)
- `details` (a `folded-text`, optional): More about it, folded behind its label until you open it, such as the line a daemon wrote.

### `facts`

A small card of labeled values, such as how an extension's last build and tests went. The window lays cards that follow one another side by side.

`{ "facts": { … } }`, with:

- `title` (text)
- `facts` (a list of `fact`)
- `rows` (true or false, optional): One fact to a row, between lines, its label in a narrow column and its value in bold, such as the answers to Claude's questions; the card spans the page instead of sitting beside the cards around it.

### `ask`

A button that asks for a line of text before it sends its request.

`{ "ask": { … } }`, with:

- `label` (text)
- `asked` (an `asked`)
- `strm` (text, optional): The stream the request goes to, when it isn't the app's own, such as the terminal Claude is in.
- `emphasis` (one of `primary`, `secondary`, `quiet`, `danger`, optional): Drawn in this emphasis. Left out, it is secondary.
- `open-lines` (a whole number, optional): Draws the field open at this many lines, with no button, such as a note under a question: it sends the request, with its text as `field`, a moment after typing stops and when the field loses focus, and shows nothing when it does. Left out, the button asks first.
- `open-text` (text, optional): What an open field holds when it draws, such as a note already kept.
- `draft` (true or false, optional): Draws an open field's text as text that becomes the field when you click it, such as a comment you could post, and goes back to text when it loses focus. Left out, an open field is always the field.

### `listing`

Rows that each carry their own buttons.

`{ "listing": { … } }`, with:

- `entries` (a list of `list-entry`)
- `grouping` (one of `as-given`, `by-workspace`, `by-group`)
- `fold-in-front` (true or false): Fold the rows whose panel is already in front of you into one line at the end.
- `empty` (text, optional): What to show when no rows are left to list. It draws as an `empty` block does, its first sentence as the title and the rest under it.
- `reorder` (text, optional): A request taking `order`, every row's key in their new order, sent when you drag a row elsewhere.
- `stacked` (true or false, optional): Draw each row's buttons under it, one to a line, its last one quiet at the end, such as the Inbox's answers and Dismiss.
- `fold-groups` (true or false, optional): Each `by-group` heading folds the rows under it, starting open; the window remembers each fold for the app.
- `selectable` (a `bulk`, optional): Lets you tick several rows and act on them together. Only rows with a `key` can be ticked.

### `tree`

Lines inside lines, such as a folder's files, each branch's children arriving when it opens.

`{ "tree": { … } }`, with:

- `label` (text): What the tree holds, for screen readers.
- `top` (a `branch`)
- `empty` (text, optional): What an open branch with nothing in it shows.
- `panel` (text, optional): The panel its files belong with, such as the terminal whose folder it shows: right-clicking a line with a `path` offers selection actions as if in that panel.

### `file-tree`

Folders as trees of their files, each folder listed as it opens, with a file icon by type on each line, a button that folds every folder, and one that shows hidden files. A line that's a link is marked as one. A file's line that names `opens` is a preview when you click it once and is kept when you double-click it, and right-clicking a line offers Open and the selection actions. A focused panel whose `key` is a path inside a root opens its folders and is selected there. The window remembers which folders are open in each workspace.

`{ "file-tree": { … } }`, with:

- `label` (text): What the tree holds, for screen readers.
- `roots` (a list of `tree-root`)
- `empty` (text, optional): What an open folder with nothing in it shows.
- `no-roots` (text, optional): What shows when there are no folders; with `no-roots-title`, the sentence under it.
- `no-roots-title` (text, optional): The title of an empty state drawn for no folders, as an `empty` block draws one, with `no-roots` as its sentence and the window's Add a folder… under it.
- `no-roots-icon` (text, optional): The named icon of that empty state.
- `panel` (text, optional): The panel its files belong with, such as the terminal in front: right-clicking a file or folder offers selection actions as if in that panel.
- `hidden` (text, optional): One of the extension's on-or-off settings: hidden files show while it's on, and the tree's eye switches it.
- `workspace` (text, optional): The workspace whose folders the roots are, as `here` gives them: the window offers Add a folder… under them and Remove from Files on each, changing that workspace's folders through `mozaic:workspace`.
- `changed` (text, optional): One of the extension's live updates, a record of `folders` whose entries changed on disk: each open folder whose branch `lists` one is listed again, keeping open folders and the selected line, and the tree's foot says it's watching.

### `choice`

A dropdown whose pick the window remembers for the app and passes back to its query as `chosen` in `here`, or sends to a request when it has `sent`.

`{ "choice": { … } }`, with:

- `label` (text)
- `options` (a list of `choice-option`)
- `chosen` (text)
- `sent` (a `sent`, optional): One of the extension's requests, sent with its payload and the pick as `chosen`, when the pick is the drawing extension's to remember, such as a sketch's. The block then shows the pick at once, draws what the extension answers, and goes back if the request fails.

### `form`

Fields with buttons under them: each button sends its request with every field's value, by name, added to its payload. What you typed stays, even across workspaces, until a button's request succeeds; then the form shows what its fields hold now, keeping only what you picked from a dropdown.

`{ "form": { … } }`, with:

- `fields` (a list of `form-field`)
- `buttons` (a list of `action`)
- `off` (a list of `button-off`, optional): Buttons greyed while a field holds a value, such as one that can't work for the option picked.
- `preview` (an `action`, optional): A request the window sends, with every field's value added to its payload, whenever the fields change while a line beside the buttons is open, labelled `label`; its answer, a string, is drawn under the form exactly as it came, such as the text of what the buttons would send.
- `anchor` (text, optional): A name for this form's place in the drawing, such as the question a pointer elsewhere on the page scrolls to; the window marks the form with it and a pointer finds it by its start.

### `menu`

A button that opens the item's menu, such as + for a new workspace.

`{ "menu": { … } }`, with:

- `text` (text)
- `detail` (text, optional)
- `tone` (one of `ok`, `warn`, `bad`, `info`, `idle`, optional)
- `menu` (a list of `entry`): What clicking the item offers.
- `more` (text, optional): A request whose reply adds entries when the menu opens, for choices worked out on demand.
- `placing` (a `placing`, optional)
- `popover` (a `popover`, optional): Opens a box of blocks in place of the menu, such as several servers each with its own Stop, drawn as the button `text` and `detail` give it.

### `tabs`

A row of tabs over the blocks after it. Like `choice`, the window remembers the pick for the app and passes it back to its query as `chosen` in `here`, so an app has one: its choice or its tabs.

`{ "tabs": { … } }`, with the fields of `choice` above.

### `editor`

Text in the window's editor, loaded and saved through the drawing extension's requests, named relative to it. As a panel's only block it fills the panel, puts its Read and Edit switch in the panel's header, and asks before the panel closes with changes unsaved.

`{ "editor": { … } }`, with:

- `path` (text): Where the text lives, such as a file's path. Its extension picks the language, and links and images in the reading view are found beside it.
- `load` (text): A request answering a record whose `content` is a content ref to the text.
- `save` (text, optional): A request taking `content`, the text kept as `content-kind`, and `base`, the hash it was loaded as, or none to save over whatever is there; it answers as `load` does. The text can't be changed without one.
- `args` (text, optional): A JSON object of arguments sent with `load` and `save` beside their own, such as which file. Left out, they take only their own.
- `content-kind` (text): What the window keeps the text as before sending `save`, a kind the extension declares in `[[swept-content]]`.
- `changed` (text, optional): A live record on the stream meaning the text changed elsewhere: the editor loads it again, asking first when you've changed it too.
- `view` (one of `read`, `edit`): Read shows the text in the reading view a `[[viewer]]` offers for its type, and as it is to edit when none does.
- `set-view` (text, optional): A request taking `view`, sent when you switch between the reading view and Edit. There's no switch without one.
- `image` (text, optional): A request taking `path` and answering a content ref, for the images the reading view shows.
- `wrap-lines` (text, optional): One of the extension's on-or-off settings that wraps long lines. Without one, they scroll sideways.
- `line-numbers` (text, optional): One that shows line numbers. Without one, they show.
- `close-brackets` (text, optional): One that types the closing bracket or quote when you type the opening one. Without one, it does.
- `auto-save` (text, optional): One that saves the text by itself a moment after you stop typing. Without one, it's saved only when you ask.
- `tools` (text, optional): A place holding `blocks`, as `package/place`, whose blocks are drawn in the panel's header and asked on the panel's stream, such as buttons that stage and commit a file.
- `continue-lists` (text, optional): One that starts the next item of a Markdown list when you press Return in one, and ends the list on an empty item. Without one, Return only starts a new line.

### `table`

Rows of values under column headings, such as a CSV file's.

`{ "table": { … } }`, with:

- `columns` (a list of text)
- `rows` (a list of lists of text): Rows of plain text, drawn when `cells` is left out or empty.
- `cells` (a list of `typed-row`, optional): Rows of typed cells, such as badges, links, and numbers, each row with its own buttons.
- `sortable` (a list of whole numbers, optional): The columns, from 0, whose titles you can click to sort by, a click again reversing them. The window sorts, and remembers the sort for the panel.
- `sorted` (a `sort-order`, optional): The sort it opens with, until you sort it yourself.
- `selectable` (a `bulk`, optional): Lets you tick several rows and act on them together. Only rows of `cells` with a `key` can be ticked.

### `output`

What a terminal printed, as pages of `mozaic:pty` output in Mozaic's content store, drawn in the terminal's colors.

`{ "output": { … } }`, with:

- `pages` (a list of text): The pages' content hashes, oldest first.
- `dropped` (a whole number): How many earlier lines left the scrollback before it finished.

### `terminal`

A terminal: the live grid and composer of the panel's shell, under its stream of what every `[[stream-source]]` answers. As a panel's only block it fills the panel.

`{ "terminal": { … } }`, with:

- `open` (text): A request taking `columns` and `rows`, sent once the grid is measured, that starts the shell at that size or reattaches to it.
- `head` (text, optional): The `[[place]]` of the one item that opens the terminal's menu at the start of the prompt line, such as `mozaic:terminal/prompt.head`: its text is the button, its `hover` the tooltip and the menu's heading.
- `lead` (text, optional): The `[[place]]` after it, such as `mozaic:terminal/prompt.where`, whose items sit in the row when they matter and always have a part of the menu.
- `trail` (text, optional): The `[[place]]` on its right.
- `tuning` (a `terminal-tuning`)

### `prose`

Markdown whose file links and paths written as code open those files beside the panel, as your Opening files setting says, with code colored as Settings → Appearance says.

`{ "prose": { … } }`, with:

- `text` (text)
- `folder` (text, optional): The folder relative links and paths start from.
- `language` (text, optional): The language unnamed code in it is most likely in, for coloring, such as `rust` or `rs`.
- `streaming` (a `streaming`, optional): Where the rest arrives while it's still being written.
- `opens` (a `sent`, optional): A request the window sends when you click a file link or a path written as code, with the path as `text` and the prose's `folder` added to its payload, to find the files it names: it answers a list of full paths, and the window opens the one, or follows your Opening files setting when there are several. Without it the window looks for the path in `folder` only.

### `diff`

A file's changes, a unified diff in Mozaic's content store, shown in one column or side by side as Settings → Appearance says.

`{ "diff": { … } }`, with:

- `path` (text)
- `patch` (text): The patch's content hash.
- `added` (a whole number)
- `removed` (a whole number)
- `exact` (true or false): Whether the patch's line numbers are the file's, so they show; a patch made from snippets of the file has none.
- `folder` (text, optional): The folder to show the path from.

### `steps`

Steps in a row, such as an agent's tool calls between two things it said.

`{ "steps": { … } }`, with:

- `items` (a list of `step`): Every step, or in a folded run only those that show anyway: steps waiting for an answer and steps still running. Earlier steps fold behind Show earlier unless one waits for an answer.
- `folder` (text, optional): The folder the steps' files are in.
- `one` (text): What one step is called, such as tool call, for Show 3 earlier tool calls.
- `many` (text): And more than one, such as tool calls.
- `tuning` (a `step-tuning`)
- `folded` (a `folded-run`, optional): Draws the run as one line that opens to all its steps, with `items` under it while it's closed.

### `toggle`

A button that's on or off, such as one of Claude's session options.

`{ "toggle": { … } }`, with:

- `label` (text)
- `on` (true or false)
- `description` (text, optional): Said when you hover over it.
- `sent` (a `sent`): One of the extension's requests, sent when it's clicked to switch it.

### `picks`

A checklist or radio list outside a form, which sends its request with the options picked as `values` each time you pick one, so the drawing extension remembers them. A tick shows at once and goes back if the request fails.

`{ "picks": { … } }`, with:

- `label` (text, optional)
- `picks` (a `picks`)
- `chosen` (a list of text): The values picked now.
- `sent` (a `sent`): One of the extension's requests, sent with its payload and the values picked as `values`.

### `meter`

How full a model's context window is, such as Claude's in a terminal, drawn as a pie with how much is left from half full, warning at a fifth left and alarming at a tenth. With no `size` it draws only its cost.

`{ "meter": { … } }`, with:

- `used` (a whole number): Tokens used.
- `size` (a whole number): Tokens the window holds.
- `cost` (a `money`, optional)
- `breakdown` (a list of `cost-line`, optional): What `cost` is made of, shown when you hover the meter.

### `graph`

Nodes and arrows between them, laid out by the window in layers: a node above the ones it points to.

`{ "graph": { … } }`, with:

- `label` (text): What it shows, for screen readers.
- `nodes` (a list of `graph-node`)
- `edges` (a list of `graph-edge`)

### `board`

Cards in columns, such as a team's work by where it stands. The board scrolls sideways when its columns don't fit. A `filter` before it narrows its cards by title, kind, detail, people, and tags.

`{ "board": { … } }`, with:

- `label` (text): What it shows, for screen readers.
- `columns` (a list of `board-column`)
- `move` (text, optional): A request taking `card`, the dragged card's key, `column`, the key of the column it's dropped in, and `before`, the key of the card it now sits above or none at the column's end, sent when you drag a card elsewhere. Without one, cards can't be dragged.
- `compact` (true or false, optional): Draws the board denser when true: tighter cards, titles cut at two lines with the whole title on hover, kind, people, and badges on one line, and columns 208 points wide instead of 248. Left out, it's drawn as it always was.

### `activity`

An extension's activity, which the window follows live: the latest first, then each new one as it comes, with a filter by any text, and each record, a fact, request, reply, refusal, or failure, opening to its details. With `log` it shows what the extension's reactor printed.

`{ "activity": { … } }`, with:

- `pkg` (text): The extension, such as `mozaic:git`.
- `shows` (one of `records`, `log`)

### `web`

A web page in a panel of its own, such as a dev server: it runs with no access to your Mac beyond the web, in a session apart from Mozaic's that keeps its sign-ins, with back, forward, reload, and Open in browser over it. Its right-click menu has Cut, Copy, Paste, and Select All with text selected, or else Back, Forward, Reload, and Copy link, then the selection actions.

`{ "web": { … } }`, with:

- `url` (text)
- `outside` (one of `new-windows`, `other-sites`): What goes to your browser instead: only links that open a new window, or also anything that leaves the page's site.
- `context` (text, optional): What the selection actions get: one of the extension's settings holding a `page-context`. Left out, a page gives its title and address; `visible-text` gives the text it shows, its first 10 KB and last 40 KB kept.
- `follows` (true or false, optional): Whether the window tells the extension each page this one goes to, as its `moved` request with `url`, sent on the stream it drew this on, a moment after the page settles and no more than every few seconds. An address it tells has no user name or password, and a page whose address looks to carry a one-time token or a secret isn't told at all.
- `at` (text, optional): The page to open in place of `url` when the window has none of its own to bring back, such as after a relaunch; only an http or https address is opened.

### `pages`

Shows the blocks after it one at a time, one for each title, such as the questions Claude asked together: a row over the shown one names it, says where it is among them, such as 1 of 3, and moves with ‹ and ›.

`{ "pages": { … } }`, with:

- `titles` (a list of text): Each page's name, drawn as a chip, or empty for none.
- `start` (a whole number): The page shown first, from 0, and shown again whenever it changes or a form on a page sends, such as the next question still waiting once you answer one.

### `stored`

Blocks kept in Mozaic's content store and drawn where this stands, such as a sketch's drawing, so a large one doesn't travel in every answer: `content` is the hash of a JSON `list<block>`, such as one kept with `mozaic_reactor::content::put`.

`{ "stored": { … } }`, with:

- `content` (text)

### `made`

A thin bar across the top of a drawing, kept in view as it scrolls, such as a sketch's: who made it, that it draws again as its file is saved, and buttons for what to do with it. The window draws it tinted when `tinted` and plain otherwise.

`{ "made": { … } }`, with:

- `maker` (text, optional): The terminal Claude made the drawing in, drawn as a button naming it that brings it forward, so long as it's still open.
- `label` (text, optional): Says where the drawing came from when `maker` isn't there to say it, such as Yours.
- `tinted` (true or false)
- `live` (true or false): Shows Live with a dot that pulses once each time `revision` changes.
- `revision` (text, optional): What the drawing was made from, which changes each time it draws again.
- `actions` (a list of `action`)

### `popover`

A button with a mark for each item and its text, such as 3 running, that opens a box of the blocks `query` answers over or under it, asked again while it's open.

`{ "popover": { … } }`, with:

- `text` (text)
- `marks` (a list of one of `working`, `waiting`, `idle`, `stopped`, `done`, `failed`, `cancelled`)
- `label` (text, optional): What the box is called, at its top and read out with the button, such as Running in mozaic.
- `detail` (text, optional): Said at the box's top beside its label, such as 3 running · 2 done.
- `query` (text): One of the extension's queries answering `list<block>`, asked on the stream the button is drawn on.

### `include`

Another extension's data, drawn where the include is and redrawn by itself whenever the query's answer changes, with nothing polled. A query answering `list<block>` is drawn as those blocks, and their buttons send their requests to the extension that answered, not to the panel the include is in. One answering records is drawn as a table, or as a card of facts when it answers one record, its columns and labels the record's field names written as words, such as Failed step for `failed-step`. While it loads it says Loading… in one quiet line, and when the query fails or its extension isn't installed it says so in red with the whole reason.

`{ "include": { … } }`, with:

- `query` (text): The query, as its extension's package and its name, such as `mozaic:git/current-repo`.
- `on` (an `included-on`, optional): Which stream to ask it on. Left out, the include's own.
- `args` (text, optional): What the query takes, as JSON, such as `{}`. Left out, nothing.

### `progress`

A line saying what something is doing now: its state as a mark, how long it has run, what it's doing, and how long since it last said anything. Every time is when it happened, so the window keeps the clocks itself and nothing is asked again each second.

`{ "progress": { … } }`, with:

- `state` (one of `working`, `waiting`, `idle`, `stopped`, `done`, `failed`, `cancelled`)
- `label` (text): The state in words, such as Working, Waiting on you, Idle, or Stopped.
- `reason` (text, optional): Why it stopped, said after the label.
- `since` (a whole number, optional): When the work began, in milliseconds since 1970, shown as how long it has run while it's working or waiting.
- `doing` (text, optional): What it's doing now, such as the tool it's running, or thinking.
- `heard` (a whole number, optional): When it last said anything, in milliseconds since 1970, shown as how long ago while it's working.
- `quiet-after` (text, optional): One of the extension's settings, in seconds: once it's been quiet this long, the line turns amber and says No activity for it. 0 never does.
- `step` (text, optional): Which step it's on, such as Step 3 of 7: Run the tests.
- `plan` (text, optional): One of the extension's queries answering `list<block>`, asked on the stream the line is drawn on, that the step opens when clicked.
- `counts-to` (a whole number, optional): When it will carry on by itself, in milliseconds since 1970. While it's set the line says the label and reason in amber and counts down to it, so the line and a card counting to the same moment agree.

### `image`

A picture: PNG, JPEG, GIF, or SVG, drawn as wide as the panel unless `width` says less, never larger than it really is, with its caption under it. Clicking it opens it in a window over everything, where another click switches between fitting the window and full size. An SVG is drawn as a picture, so it runs no script. An extension names its source with `content`, or with `path` and `load`; a sketch names it with `path` alone.

`{ "image": { … } }`, with:

- `alt` (text): What the picture shows, for screen readers and while it loads or can't be shown.
- `caption` (text, optional): Said under the picture.
- `width` (a whole number, optional): How wide to draw it, in pixels, when that's less than the panel's width.
- `content` (text, optional): The hash of the picture in Mozaic's content store. Not written in a sketch.
- `format` (one of `png`, `jpeg`, `gif`, `svg`, optional): What kind of picture `content` is. Left out, it's taken from the file name in `path`. Not written in a sketch.
- `path` (text, optional): Where the picture is, such as a file's path. In a sketch, a PNG, JPEG, GIF, or SVG file of at most 5 MB, relative to the sketch file and inside its folder or its project.
- `load` (text, optional): A request of the extension taking `path` and answering a content ref, as the editor's `image` does. Not written in a sketch.

### `opened`

Panels something opened that you haven't looked at yet, drawn as one button naming the panel, or a count with a list of them. Panels that have closed are left out, and nothing draws when none are left.

`{ "opened": { … } }`, with:

- `panels` (a list of text): Panel ids, in the order they opened.
- `style` (text, optional): One of the extension's settings holding `line` or `chip`, which of the two draws this notice: as a line in place, or as a chip floating above the prompt. Left out, a line.
- `floating` (true or false): Whether this is the chip, drawn only while `style` says chip, with × to dismiss it, and the line is drawn only while it says line.
- `seen` (a `sent`): Sent when the notice is clicked or dismissed, to clear it.

### `headline`

The top of a page about one thing, such as a pull request: a small line saying where it is, its title large with its number, a pill saying where it stands, a line saying who and what, and buttons, the first `primary`, with the rest under ⋯.

`{ "headline": { … } }`, with:

- `title` (text)
- `number` (text, optional): Drawn muted after the title, such as #30659.
- `crumb` (text, optional): A small line over the title saying where it is, such as its repository.
- `icon` (text, optional): A named icon, as a section's, drawn in a tile before the title.
- `state` (a `badge`, optional): Where it stands, drawn as a pill leading the byline, such as Open.
- `byline` (a list of `byline-part`)
- `primary` (an `action`, optional)
- `actions` (a list of `action`)
- `menu` (a list of `entry`): What ⋯ offers.
- `band` (true or false): Drawn on a shaded band across the page. Tabs straight after it then draw as the page's own underlined tabs.

### `card`

A frame holding the blocks after it, such as a comment in a conversation or a file's changes: a header saying whose it is or what it's about, and the blocks it holds under it.

`{ "card": { … } }`, with:

- `holds` (a whole number): How many of the blocks after it it holds, counting those inside any card it holds.
- `person` (text, optional): Who it's from, drawn as their initials in a round tile and their name in bold.
- `title` (text, optional): What it's about, in bold, when it isn't from someone, such as Description.
- `path` (text, optional): The file it's about, drawn as code and cut from the left when it doesn't fit; its header stays in view while its changes scroll, and the diffs it holds leave out their own file line.
- `said` (text, optional): Said after the person, the title, or the path, such as opened this yesterday.
- `badges` (a list of `badge`)
- `label` (text, optional): A small label at the header's end, such as Author.
- `color` (text, optional): A palette color tinting its frame, its header, and the person's tile, such as purple for Claude's.
- `actions` (a list of `action`): Buttons at the header's end.
- `rail` (true or false): On a timeline: the person's tile in a gutter beside the card, joined by a line to the cards and events before and after it.
- `priority` (one of `keep`, `fold`, `drop`, optional): What the window may leave out in a panel narrower than 360 points: with `fold` it draws only the header, with ▸ to open it, and with `drop` it leaves out the card and the blocks it holds. Left out, keep.

### `event`

Something that happened, on the timeline between cards, such as a vote: a mark of its tone, who did it, what they did, and when.

`{ "event": { … } }`, with:

- `tone` (one of `ok`, `warn`, `bad`, `info`, `idle`, optional)
- `person` (text, optional)
- `text` (text): What they did, after their name, such as approved these changes.
- `when` (text, optional)

### `bar`

How much of something is used, drawn as a bar under its label and value, such as a usage limit. The bar is amber from `warn-at` and red from `alarm-at`.

`{ "bar": { … } }`, with:

- `label` (text)
- `percent` (a whole number): How full it is, from 0 to 100, said after the label.
- `detail` (text, optional): Said under the bar, such as when it resets.
- `warn-at` (a whole number, optional): The percent from which it draws amber. Left out, 75.
- `alarm-at` (a whole number, optional): The percent from which it draws red. Left out, 90.
- `tone` (one of `ok`, `warn`, `bad`, `info`, `idle`, optional): Its color when the extension knows better than the levels, such as from limits you set; left out, it follows `warn-at` and `alarm-at`.

### `checklist`

Lines each marked met, failed, waiting, under way, or open, such as a story's acceptance criteria or a pull request's checks.

`{ "checklist": { … } }`, with:

- `checks` (a list of `check`)
- `numbered` (true or false, optional): Numbers the checks 1, 2, 3 before their marks, for steps taken in order.

### `section`

A heading over a group of blocks, with how many it holds, a fold that hides the blocks after it, a sort, and buttons. A section inside another section's fold draws one level down.

`{ "section": { … } }`, with:

- `title` (text)
- `count` (text, optional): Drawn muted after the title, such as 12 or 3 of 12.
- `folds` (a whole number, optional): How many of the blocks after it its fold hides, drawn with a caret before the title. Left out, the heading has no fold.
- `closed` (true or false, optional): Whether the fold starts closed.
- `sort` (a `choice`, optional): A dropdown at the end of the heading that sorts what's under it, such as Newest first. It acts as a `choice` does: the window remembers the pick for the app, or sends it when it has `sent`.
- `actions` (a list of `action`): Quiet buttons at the end of the heading.
- `priority` (one of `keep`, `fold`, `drop`, optional): What the window may leave out in a panel narrower than 360 points: with `fold` its fold starts closed, and with `drop` it leaves out the heading and the blocks its fold hides. Left out, keep.
- `remember` (true or false, optional): The window remembers this heading's fold for the app, by its title, as it does a listing's `fold-groups`.
- `check` (a `heading-check`, optional): A checkbox drawn at the start of the line, before the fold's caret and the title. Clicking it, or pressing Space on it, sends its request and doesn't fold the section; it shows the new state at once and then follows what you draw next.
- `rename` (an `asked`, optional): Makes the title editable, as a `header`'s `rename` does.

### `empty`

What shows where there is nothing yet, such as an empty inbox: an icon, a title, a sentence saying what to do, and a button. It's a block of its own, so an app draws it in place of the list it has nothing to put in.

`{ "empty": { … } }`, with:

- `icon` (text, optional): A named icon, as a section's, drawn in a small tile above the title.
- `title` (text)
- `detail` (text, optional)
- `action` (an `action`, optional)

### `code-places`

Spots in files' code, each its line number and that line's code, colored for the file's language with its part marked, under its file's name and folder in the order they come. Clicking one goes there as go to definition does: a panel already showing that line moves to it, or the file opens beside the panel.

`{ "code-places": { … } }`, with:

- `places` (a list of `code-place`)

### `stats`

A row of numbers that read at a glance, such as a change's files, lines, and commits, wrapping onto more lines when the panel is narrow.

`{ "stats": … }`, holding a list of `stat`.

### `excerpt`

Lines of a file under its name, numbered from `first-line` and colored for its language, with a sentence over them saying what they do, such as the lines a change is about in a pull request tour. Clicking the name opens the file at that line.

`{ "excerpt": { … } }`, with:

- `path` (text): The file, as an absolute path.
- `first-line` (a whole number): The number of the first line of `code`, from 1.
- `code` (text)
- `language` (text, optional): Its language, such as `rust`. Left out, it's taken from the file's name.
- `says` (text, optional): What these lines do, in a sentence.

### `group`

Lays out the blocks after it together, such as cards side by side: `holds` of them, counting those inside any card, section, or group it holds. The window sets the gaps and the widths, so nothing in it names a size, and a row or grid stacks when the panel is narrow.

`{ "group": { … } }`, with:

- `holds` (a whole number)
- `arrangement` (one of `stack`, `row`, `grid`)

### `options`

Two to four choices drawn as cards side by side, or one under another when the panel is narrow, with the one recommended and the one built now marked, such as the ways a design could go. Clicking a card picks it: the window remembers the pick for the app, as a `choice` does, or sends `sent` with the pick as `chosen`.

`{ "options": { … } }`, with:

- `label` (text)
- `options` (a list of `option-card`)
- `recommended` (text, optional): The `value` of the choice you'd pick, marked Recommended.
- `built` (text, optional): The `value` of the choice that's built now, marked Built.
- `chosen` (text, optional): The `value` picked now.
- `sent` (a `sent`, optional): One of the extension's requests, sent with its payload and the pick as `chosen`, when the pick is the drawing extension's to remember, such as a sketch's.

### `caption`

A small muted line, such as a note under a picture or a table, where `text` is the body.

`{ "caption": … }`, holding text.

### `chart`

A chart drawn by the window at the panel's width. Pointing at it, or moving with the arrow keys once you tab to it, says the values at one point.

`{ "chart": { … } }`, with:

- `title` (text)
- `kind` (one of `line`, `bars`, `bars-sideways`)
- `series` (a list of `series`): One or more. Several lines name themselves at their ends; several sets of bars get a key.
- `x` (a `chart-axis`, optional)
- `summary` (text): What the chart shows in a sentence, said to screen readers, such as Build time fell from 48s to 38s over 14 builds.
- `stacked` (true or false): Piles the series of bars in one bar instead of side by side.
- `grid` (true or false, optional): Draws grid lines. Left out, it does.
- `area` (true or false, optional): Fills under a line, when there is one series. Left out, it does.

### `shortcut`

The keys that do something, each in a box of its own, written as a `shortcut` setting is, such as `CmdOrCtrl+Shift+K`. It doesn't bind them.

`{ "shortcut": … }`, holding text.

### `breadcrumbs`

Where you are, as a trail of the pages above it, each but the last a link. A trail too wide for the panel folds its middle into …, which opens in a menu.

`{ "breadcrumbs": … }`, holding a list of `crumb`.

### `conflict`

One merge conflict in a file: what you have and what's coming in side by side, one over the other in a narrow panel, with what was there before folded under them.

`{ "conflict": { … } }`, with:

- `path` (text)
- `index` (a whole number): Which conflict in the file this is, from 1.
- `total` (a whole number): How many conflicts the file has.
- `ours` (a `conflict-side`): Your side.
- `theirs` (a `conflict-side`): The side coming in.
- `base` (a `conflict-side`, optional): What was there before both changed it.
- `take` (a list of `action`): What to do with it, such as Take ours, Take theirs, Take both, and Edit by hand, each a request of the extension's that writes the file. A button labelled Edit by hand is drawn quiet, apart from the rest. Answer a take with an `undo` to offer Undo.
- `context` (text, optional): The line above the conflict, such as the function it is in.
- `resolved` (a `conflict-side`, optional): What it was resolved to, such as the side you took. Once set, the block folds to one line naming it, which opens to the text, and draws no sides or buttons.

## Parts of blocks

What the blocks' fields hold, by name.

### `asked`

Asks for a line of text, then sends the request with the text as `field` in the payload.

- `request` (text)
- `payload` (text)
- `field` (text)
- `placeholder` (text)

### `badge`

A short label on a row, such as Customized or Tests failed.

- `text` (text)
- `tone` (one of `ok`, `warn`, `bad`, `info`, `idle`, optional): A state, such as a failure, drawn in its tone's color.
- `color` (text, optional): A palette color for a kind rather than a state, such as purple for Customized; a tone wins over it.

### `board-card`

A card on a board, such as a work item: a stripe of its color, its kind and title, who it's assigned to, its badges, what it links to, and buttons for what to do next.

- `key` (text): Names the card for `move`.
- `title` (text)
- `detail` (text, optional): Muted text under the title, such as a line saying what the card is, cut short with the whole text on hover.
- `kind` (text, optional): Said small with the title, such as Story 1201.
- `color` (text, optional): A palette color for the stripe along the card's leading edge, such as blue for a story and red for a bug.
- `people` (a list of text): Who it's assigned to, each drawn as initials in a round tile and named on hover.
- `badges` (a list of `badge`): Labels under the title.
- `links` (a list of `item`): What it links to, each showing its text, its detail, and its tone, and opening its menu when clicked, such as a pull request and how its review stands.
- `actions` (a list of `action`): Buttons at the card's foot for what to do with it next, such as Start work or Review, the first drawn as the main one.
- `current` (true or false): Marks the card that's yours or that you're on.
- `popup` (a `sent`, optional): One of the extension's requests answering `list<block>`, drawn in a window over everything when the card is clicked, which Done, Esc, or a click outside closes. It wins over `open`.
- `open` (an `action`, optional): What clicking the card does when it has no `popup`.
- `menu` (a list of `entry`): What right-clicking the card offers.
- `tags` (a list of text): What a `filter` chip matches; never shown.

### `board-column`

A column of cards on a board.

- `key` (text): Names the column for `move`.
- `title` (text)
- `cards` (a list of `board-card`)
- `total` (a whole number, optional): How many cards it holds in all, when it shows fewer, such as only the latest it finished. Each column shows its count.
- `empty` (text, optional): What it shows while it holds no cards. It draws as an `empty` block does, its first sentence as the title and the rest under it.

### `branch`

A request on the app's own stream whose reply, a `list<tree-node>`, gives a branch's children when it opens.

- `request` (text)
- `payload` (text)
- `lists` (text, optional): The folder it lists, as a file tree's `changed` updates name it.

### `bulk`

Lets you tick several rows of a `listing` or `table` and act on them together. A tick box leads each row with a `key`, and once any is ticked a bar above the rows says how many and offers `actions`. Space ticks a row, Shift-click ticks a range, the bar's box ticks every row, and Esc clears.

- `actions` (a list of `action`): The bar's buttons. Each sends its request with the ticked rows' keys, a list in the rows' order, added to its payload under `field`; its `confirm` and `emphasis` apply as on any button. To offer Undo, as for any button, answer the request with a record whose `undo` field holds an `undo`.
- `field` (text): The name the ticked keys go under in each button's payload, such as `keys`.
- `on-request` (true or false, optional): Keeps the list as it is until you press Select, which sits at the end of the section heading right above the list, or above the list when there is none. Done, Esc, or using one of the bar's buttons puts it back. Left out, the tick boxes always show.

### `button-off`

A form's button that can't be used while one of its fields holds a value, greyed with why.

- `request` (text): The button, by its request.
- `field` (text)
- `value` (text)
- `why` (text): What pointing at the greyed button says.

### `byline-part`

A piece of a headline's byline.

One of:

- `{ "text": … }`, holding text: Plain words, such as wants to merge 1 commit into.
- `{ "person": … }`, holding text: A person, drawn as their initials in a round tile and their name in bold.
- `{ "code": … }`, holding text: A name drawn as code, such as a branch.
- `{ "badge": … }`, holding a `badge`

### `chart-axis`

What a chart's points stand for.

- `labels` (a list of text): One for each point, such as a day or a step's name.
- `unit` (text, optional): The values' unit, said after each, such as `s` or `MB`.

### `check`

One line of a checklist.

- `tone` (one of `ok`, `warn`, `bad`, `info`, `idle`): Its mark: ok is met, bad failed, warn waiting on someone, info under way, and idle still open.
- `label` (text)
- `detail` (text, optional)
- `chips` (a list of text): Short labels at its end, such as the units of work that meet it.

### `choice-option`

- `value` (text)
- `label` (text)

### `code-place`

A spot in a file's code, such as one place a name is used.

- `path` (text): The file, as an absolute path.
- `line` (a whole number): The line, from 1.
- `column` (a whole number): The column, from 1, counted as the editor counts, in UTF-16 code units.
- `end` (a whole number): The column, from 1, just after the part to mark, on the same line.
- `text` (text): The line's code.

### `color-field`

What a `color` field offers.

- `palette` (a list of text, optional): The colors to offer, by their names in the theme, such as `red`, `green`, and `blue`. Left out, every color from `red` to `pink`.

### `command-input`

A command's field in a sheet's terminal, whose `command` runs what you type, such as `mozaic http`.

- `name` (text)
- `command` (text)
- `example` (text, optional)
- `text` (text)

### `conflict-side`

One side of a merge conflict.

- `label` (text): Whose it is, such as a branch's name.
- `text` (text)
- `language` (text, optional): Its language, such as `rust`. Left out, it's taken from the file's name.

### `cost-line`

One part of a meter's cost, such as what its subagents cost.

- `label` (text)
- `cost` (a `money`)

### `crumb`

One step of a `breadcrumbs` trail.

- `label` (text)
- `request` (an `action`, optional): What clicking it does. The last step, the page you're on, has none.

### `does`

What picking an entry does.

One of:

- `{ "request": … }`, holding a `sent`
- `{ "ask": … }`, holding an `asked`
- `{ "link": … }`, holding text
- `{ "copy": … }`, holding text
- `{ "copy-answer": … }`, holding a `sent`: Sends the request and copies its answer, a string, such as what a command printed.
- `{ "panel": … }`, holding text: Brings a panel in front, opening its workspace first when it's elsewhere.
- `{ "setting": … }`, holding a list of `setting-change`: Saves the extension's own settings, as Settings does.
- `{ "sheet": … }`, holding a `sheet`: Opens a panel as a sheet; ⇧ in the palette keeps it in the workspace at once.
- `{ "note": … }`, holding text: Opens the window's box for adding to your notes file, with this title.
- `{ "close-workspace": … }`, holding text: Closes this workspace: the window asks first when panels would close, sends `mozaic:workspace/close-workspace`, then ends the panels only it held, as closing them does.
- `{ "submenu": … }`, holding a list of `sub-entry`: Opens a menu of its own beside the entry, drawn with the entry's `description` at its end as the value in effect now, such as the model. One level only, since a `sub-entry` can't nest.
- `"heading"`: Does nothing: the entry is a heading over the entries after it, with its description at its end.
- `{ "detail": … }`, holding a `meter`: Does nothing: the entry draws the meter's context bar with its tokens, then its cost with each line of its breakdown.

### `entry`

Something to pick from an item's menu.

- `label` (text)
- `description` (text, optional)
- `current` (true or false): Marks the entry in effect now, such as the current branch.
- `does` (a `does`)
- `fold` (a `fold-group`, optional): Lists the entry under a heading that folds, in any dropdown or menu that shows entries. Entries next to each other with the same title share one heading; entries without a group are listed as before.
- `shortcut` (text, optional): The keys that do the same, such as ⌘K, shown at the entry's end. Saying it doesn't bind it.

### `fact`

One labeled value on a `facts` card.

- `label` (text)
- `value` (text)
- `tone` (one of `ok`, `warn`, `bad`, `info`, `idle`, optional)
- `quoted` (true or false, optional): The value is someone's own words, such as an answer typed under Other, drawn in italics.
- `detail` (a `folded-text`, optional): More about it, folded under the value, such as the question an answer is to.
- `was` (text, optional): The value it replaced, struck through after it, such as an answer you changed.
- `change` (a `form`, optional): A form that changes the value, opened in its place by Change… and closed by Cancel or once one of its buttons' requests succeeds, such as a question's options to answer it again.
- `aside` (text, optional): Quiet words after the value, such as how it was picked.

### `field-input`

An `[[input-mode]]`'s field, by its prefix, holding this text.

- `prefix` (text)
- `text` (text)

### `filter-chip`

One of a filter's chips: it keeps the rows whose tags include `tag`.

- `label` (text)
- `tag` (text)
- `tone` (one of `ok`, `warn`, `bad`, `info`, `idle`, optional): Colors the chip while it matches any row, such as bad for Needs you.
- `sends` (an `action`, optional): When set, picking the choice sends this request instead of narrowing the rows, and it is listed after the others under a separator, uncounted, such as Store beside the installed choices.

### `fold-group`

A group of entries in a menu that folds, such as the agents of the other workspaces.

- `title` (text): The heading the group's entries are listed under, which folds and opens them.
- `closed` (true or false): Starts folded, so its entries show only once the heading is opened.

### `folded-run`

A run drawn as one line saying what it did, its steps asked for only once it opens, so it costs the same to draw however many it has.

- `summary` (text): What the whole run did, such as Read 12 files · ran 5 commands · edited 3 files.
- `count` (a whole number): How many steps it has, so the window can say how many earlier ones `query` leaves out.
- `query` (text): One of the extension's queries answering `list<step>`, every step of the run, asked on the stream the run is drawn on with `args`, a JSON object, and followed while the run is open.
- `args` (text)

### `folded-text`

Text folded behind ▸ and its label until you open it.

- `label` (text)
- `text` (text)

### `form-field`

- `name` (text): Its name in the payload.
- `label` (text)
- `input` (a `form-input`)
- `value` (text): What it holds when the form shows, such as the option picked at first.
- `segmented` (true or false, optional): For a `choice` field: draws its options as segments side by side instead of a dropdown. Without it, the window draws segments for four options or fewer.

### `form-input`

What a form's field takes.

One of:

- `{ "line": … }`, holding text: A line of text, with this placeholder.
- `{ "lines": … }`, holding text: Several lines of text, such as a description, with this placeholder.
- `{ "choice": … }`, holding a list of `choice-option`: One of these, picked from a dropdown.
- `{ "picks": … }`, holding a `picks`: Options listed in the form, whose values picked the payload holds as a list; the field's `value` holds those picked at first as a JSON list.
- `"removable"`: Text that goes as it is, such as what you right-clicked sent with what you write, shown in a box with an × that leaves it out.
- `{ "number": … }`, holding a `number-range`: A whole number in a stepper with − and +, arrow keys, and typing; the field's `value` holds it as text, such as `"8"`, and the payload holds it as a number kept within its range.
- `"toggle"`: A switch; the field's `value` is `"true"` or `"false"`, and the payload holds a bool.
- `{ "path": … }`, holding one of `file`, `folder`: A path in a field with Choose… and the paths used lately; the payload holds it as text.
- `{ "combo": … }`, holding a list of `choice-option`: A field that offers these choices as you type and keeps what you typed when it matches none; the payload holds the text, which is the picked choice's value when you pick one.
- `{ "list": … }`, holding a `list-field`: Several words or lines as chips in one box: Enter or a comma adds what you typed, pasting several lines adds each, and × or Backspace in the empty box removes one. The field's `value` holds them as a JSON list, such as `["target", "dist"]`, and the payload holds a list of text.
- `{ "pairs": … }`, holding a `pair-field`: Rows of a name and a value, such as environment variables, with + to add one and × to remove one; pasting `NAME=value` lines fills a row each, and a name used twice says so and stops the form's buttons. The field's `value` holds them as a JSON list of `{"name": …, "value": …}`, and the payload holds that list.
- `{ "moment": … }`, holding a `moment-field`: A date and time: chips for the `quick` picks, and Pick… for a box that takes a date, a time, or words such as in 3 days, with the date it understood written under it. The field's `value` holds the moment as text, in milliseconds since 1970, and the payload holds it as a number. A field with nothing picked is left out of the payload.
- `{ "slider": … }`, holding a `slider`: A slider between two numbers, moved by dragging or the arrow keys, with its value beside it. The field's `value` holds it as text and the payload holds a number.
- `{ "color": … }`, holding a `color-field`: Mozaic's colors as dots in a row, and a dashed dot that picks any other. The field's `value` holds a color's name, such as `blue`, or `#rrggbb`, and the payload holds the same.

### `graph-edge`

An arrow from one node to another, such as from an extension to one it uses.

- `from` (text)
- `to` (text)
- `style` (one of `solid`, `dashed`)
- `faint` (true or false): Drawn faint, such as a connection that holds only while the other is installed.
- `label` (text, optional): Words on the arrow, drawn as a small chip near its middle, slid along until it covers no other arrow, label, or node. One line, cut at about 26 letters, whole on hover.
- `ends` (one of `forward`, `both`, `none`, optional): Where it has arrowheads; left out, `forward`. Two arrows between the same pair in opposite directions are drawn apart.
- `change` (one of `added`, `changed`, `removed`, optional): What a change did to it, shown as it is on a node.

### `graph-node`

A box in a graph, such as an extension in the connections map.

- `id` (text): Unique within the graph; edges name it.
- `label` (text)
- `detail` (text, optional): Said under the label, such as a version.
- `tone` (one of `ok`, `warn`, `bad`, `info`, `idle`, optional)
- `action` (an `action`, optional): Sent when you click it.
- `shape` (one of `rectangle`, `round-edges`, `stadium`, `subroutine`, `cylinder`, `circle`, `asymmetric`, `rhombus`, `hexagon`, `parallelogram`, `parallelogram-alt`, `trapezoid`, `trapezoid-alt`, `double-circle`, optional): Its outline; left out, a rectangle. A node grows up to twice as wide for a long label, then cuts it, with the whole label on hover.
- `change` (one of `added`, `changed`, `removed`, optional): What a change did to it; left out, it is drawn as it is. How it shows follows the Graph changes setting: tinted green, blue, or red, or outlined with a mark. A key under the graph says which is which.
- `at` (a `graph-point`, optional): Where its top left sits, such as where you moved it, in a graph drawn on the canvas by a `bare` panel. Left out, the layout places it; a graph inside a panel always lays out every node.

### `graph-point`

A spot in a graph, in pixels at 100% from the graph's top left.

- `x` (a whole number)
- `y` (a whole number)

### `heading-check`

The checkbox at the start of a `section-heading`, for something you tick, such as a draft you mean to post.

- `checked` (true or false)
- `label` (text, optional): What a screen reader says for it, such as Post this draft. Left out, it says the heading's title.
- `sent` (a `sent`): One of the extension's requests, sent when it's clicked to switch it.

### `included-on`

Where an include asks its query.

One of:

- `"panel"`: The stream the include is drawn on, which is the panel's own.
- `"beside"`: The terminal beside the panel: the first in its group, or else the first in its workspace.
- `{ "named": … }`, holding text: One stream, by its id.

### `item`

- `text` (text)
- `detail` (text, optional)
- `tone` (one of `ok`, `warn`, `bad`, `info`, `idle`, optional)
- `menu` (a list of `entry`): What clicking the item offers.
- `more` (text, optional): A request whose reply adds entries when the menu opens, for choices worked out on demand.
- `placing` (a `placing`, optional)
- `popover` (a `popover`, optional): Opens a box of blocks in place of the menu, such as several servers each with its own Stop, drawn as the button `text` and `detail` give it.

### `list-entry`

A row with its own buttons, drawn on the row.

- `row` (a `row`)
- `actions` (a list of `action`)
- `key` (text, optional): Names the row for `reorder`.
- `glyph` (text, optional): Shown in a tile of `color` in place of the tone dot, such as a workspace's glyph.
- `color` (text, optional): A palette color for the glyph's tile and the current row's edge.
- `current` (true or false): Marks the row you're on.
- `open` (an `action`, optional): What clicking the row does.
- `rename` (an `asked`, optional): Makes the label editable by double-clicking it or Rename in its menu, sending this with the new text.
- `menu` (a list of `entry`): What right-clicking the row offers.
- `workspace` (text, optional): The workspace the row is about, whose `mozaic:workspace/row` items the window shows after it.
- `icon` (text, optional): A named icon shown in place of the tone dot, as a section's.
- `controls` (a list of `item`): Menus drawn at the row's end, each showing its text and opening its entries, such as where a rail button sits.
- `badges` (a list of `badge`): Labels after the row's name.
- `edge` (one of `ok`, `warn`, `bad`, `info`, `idle`, optional): Marks the row with its tone along its leading edge, such as one that needs you.
- `tags` (a list of text): What a `filter` chip matches; never shown.
- `group` (text, optional): The heading the row sits under when the listing groups `by-group`.
- `mark` (one of `working`, `waiting`, `idle`, `stopped`, `done`, `failed`, `cancelled`, optional): Shown in place of the tone dot: how something running stands, such as a subagent that's done. A filled dot while it's working, an amber one while it's waiting on you, a ring when idle, ✓ when done, ✕ when failed, a red square when it stopped by itself, and a grey one when you cancelled it.
- `hint` (text, optional): Shown when you point at the row, such as what an extension does when its row shows only its name.
- `detail-lines` (a whole number, optional): Limits the row's detail to this many lines, ending in an ellipsis, with a More button that shows the rest.
- `unfold` (a `sent`, optional): One of the extension's requests answering `list<block>`, drawn under the row when its caret opens it.

### `list-field`

What a `list` field takes.

- `placeholder` (text, optional): What the box says while it is empty.

### `moment-field`

What a `moment` field offers.

- `quick` (a list of text): The chips to offer, in English, each read as the box reads what you type, such as `In 1 hour`, `Tomorrow 9am`, or `Next Monday`. A chip the window can't read is left out.
- `min` (a whole number, optional): The earliest moment it takes, in milliseconds since 1970.
- `max` (a whole number, optional): The latest moment it takes, in milliseconds since 1970.

### `money`

- `amount` (a number)
- `currency` (text): Its ISO 4217 code, such as USD.

### `number-range`

What a `number` field counts within.

- `min` (a whole number, optional)
- `max` (a whole number, optional)
- `step` (a whole number, optional): How far − and + move it; 1 when left out.
- `suffix` (text, optional): A unit drawn after it, such as `px` or `min`.

### `option-card`

One of an `options` block's choices: its name, what it is, what's for and against it, and a picture of it.

- `value` (text)
- `label` (text)
- `says` (text, optional): What it is, in a sentence.
- `pros` (a list of text): What's for it, a few words each, marked ✓.
- `cons` (a list of text): What's against it, marked ✕.
- `picture` (an `image`, optional)

### `pair-field`

What a `pairs` field takes.

- `name-placeholder` (text, optional): What an empty name box says, such as NAME.
- `value-placeholder` (text, optional): What an empty value box says.

### `pick-option`

One of a `picks` field's options, with what picking it means.

- `value` (text)
- `label` (text)
- `description` (text, optional)

### `picks`

Options listed with their descriptions, picked with radio buttons or, when `many`, checkboxes.

- `options` (a list of `pick-option`)
- `many` (true or false): Whether you can pick more than one.

### `placing`

How an item takes part in the terminal's row and menu.

- `quiet` (a `quiet`, optional): Leaves the item out of the row, as `quiet` says; the terminal's menu always lists it.
- `section` (text, optional): The heading over the item's part of the terminal's menu, such as Branch; items next to each other with one heading share it.
- `inline` (true or false): Lists the item's entries in the terminal's menu as choices, such as where the shell runs, instead of as a submenu named by its text.
- `hover` (text, optional): Said when you point at the item, which also heads the terminal's menu for an item in `prompt.head`, such as a folder's full path.

### `quiet`

When an item stays out of the terminal's row, leaving it only in the terminal's menu.

One of:

- `"menu-only"`: Always, such as git while the branch is the default and clean.
- `{ "after-seconds": … }`, holding a whole number: After this many seconds from when the item first appeared, such as a port's chip.

### `sent`

Sends one of the extension's requests with a JSON payload, its name relative to the extension.

- `request` (text)
- `payload` (text)

### `series`

One line, or one color of bar, of a chart.

- `label` (text): Its name, said at the end of its line, or in the key under bars.
- `points` (a list of numbers): One value for each of the axis's labels.
- `tone` (one of `ok`, `warn`, `bad`, `info`, `idle`, optional): A color for what it means, such as bad for failures. Left out, each series takes a color of its own.

### `setting-change`

One of the drawing extension's own settings and the value to save, as JSON. `key` is its name, or a path into a record of settings.

- `key` (a list of text)
- `value` (text)

### `sheet`

A panel floating over the canvas, which you keep in the workspace or dismiss.

- `title` (text): What it's called, such as Shell.
- `request` (text): One of the extension's requests whose reply is the panel to show, sent with `payload`.
- `payload` (text)
- `panel` (text): The kind of panel it answers, such as `mozaic:terminal`.
- `keep` (text, optional): Sent with `panel` once you keep it in the workspace.
- `dismiss` (text, optional): Sent with `panel` when you dismiss it.
- `input` (a `sheet-input`, optional)

### `sheet-input`

How a sheet's terminal starts taking what you type.

One of:

- `{ "field": … }`, holding a `field-input`
- `{ "command": … }`, holding a `command-input`
- `{ "typed": … }`, holding text: Typed into the shell as it is.

### `slider`

What a `slider` field counts within.

- `min` (a whole number)
- `max` (a whole number)
- `step` (a whole number, optional): How far one arrow key or one notch moves it; 1 when left out.
- `suffix` (text, optional): A unit drawn after the value, such as `px` or `min`.

### `sort-order`

Which column a table sorts by and which way.

- `column` (a whole number): The column, from 0.
- `descending` (true or false)

### `stat`

One number in a `stats` row: what it counts, its value drawn large over it, and how it changed.

- `label` (text)
- `value` (text)
- `change` (text, optional): A short change said after the value, such as +1,088 / −7.
- `tone` (one of `ok`, `warn`, `bad`, `info`, `idle`, optional): Colors the value, such as bad for failing tests.
- `trend` (a list of numbers, optional): The last values, oldest first, drawn as a small line beside the value, such as the last build times.

### `step`

One step of a run, such as a tool call an agent made: a row that opens to what it did.

- `id` (text): Its id within its run, the same as it changes.
- `tone` (one of `ok`, `warn`, `bad`, `info`, `idle`)
- `chip` (text)
- `title` (text)
- `explained` (text, optional): What it does in plain words, shown in place of the title while the run's `explain` setting is on.
- `note` (text, optional): Said after the title, such as how you answered it.
- `files` (a list of text): Paths it names, from the run's folder, each with `:line` when it has one: shown by name and opened beside the panel when clicked, while the run's `files` setting is on.
- `diffs` (a list of `diff`)
- `texts` (a list of `step-text`)
- `answers` (a list of `step-button`): Answers it waits for: it shows even among folded steps, open.
- `open` (true or false): Open from the start, such as when it failed.
- `opened` (a list of text, optional): Panels this step opened beside the window's terminal, by id, each a quiet button that shows it. One that has since closed is left out.
- `running-since` (a whole number, optional): When the step began running, in milliseconds since 1970, such as a command Claude runs itself. Once 5 seconds have passed since, the window draws the step blue with its chip saying running and counting up; until then it is drawn as given. Leave it out once the step ends.

### `step-button`

A button under a step, such as one answer to the question it asks.

- `label` (text)
- `tone` (one of `ok`, `warn`, `bad`, `info`, `idle`): `ok` draws it as the one to pick, `bad` as the one to think twice about.
- `sent` (a `sent`)

### `step-text`

Text a step shows once it opens, worked out then, such as the command a tool ran: `sent` answers a string.

- `label` (text)
- `sent` (a `sent`)

### `step-tuning`

The extension's own settings a run of steps is drawn by, each by its name. Mozaic's default stands in for one left out.

- `shown` (text, optional): One holding a `shown-steps`. Left out, only the last shows.
- `explain` (text, optional): On or off: titles in plain words. Left out, they show.
- `expand` (text, optional): On or off: every step with diffs opens, not only those waiting for you.
- `files` (text, optional): On or off: steps show their files. Left out, they do.

### `streaming`

Where text still being written arrives: the extension's live update `update`, each a record of `key`, `offset`, and `text`, adding `text` at `offset` in everything written so far.

- `update` (text)
- `key` (text): The updates' `key` that this text's have.
- `since` (a whole number): How much of everything written so far the text already holds, in UTF-16 code units.

### `sub-entry`

Something to pick from a `submenu`, which sends a request.

- `label` (text)
- `description` (text, optional)
- `current` (true or false): Marks the entry in effect now, such as the current model.
- `sent` (a `sent`)
- `swatch` (text, optional): A palette color drawn as a circle in place of the label, such as a sticky note's colors. A submenu whose entries all have one is drawn as a row of circles, the label kept for screen readers and the tooltip.

### `terminal-tuning`

The extension's own settings a terminal is drawn by, each by its name. Mozaic's default stands in for one left out.

- `density` (text, optional): One holding a `density`, the one its stream starts in; the prompt line switches it.
- `keep-open` (text, optional): A number: how many of the latest entries stay open.
- `chapters` (text, optional): One holding `chapters`.
- `spacing` (text, optional): One holding a `spacing`.
- `cursor` (text, optional): One holding a `cursor-shape`.
- `option-as-meta` (text, optional): On or off: Option acts as Meta.
- `font` (text, optional): The font, as CSS names it; empty uses Mozaic's monospace font.
- `font-size` (text, optional): The font's size in pixels.

### `tree-root`

A folder at the top of a file tree, under a header of its own that stays in view while you scroll its files.

- `path` (text): The folder's full path.
- `label` (text): Its name in the header.
- `detail` (text, optional): Said after the name, such as where the folder is.
- `badges` (a list of `badge`): Short labels at the header's end, such as front for the folder of the terminal in front.
- `top` (a `branch`): The folder's files and folders, listed when it opens.
- `place` (text, optional): A `[[place]]` whose items follow the name, such as the branch, asked on `strm`.
- `strm` (text, optional): The stream `place`'s items are asked on, such as a terminal working in the folder.

### `typed-cell`

One cell of a typed row.

- `kind` (one of `text`, `badge`, `link`, `code`, `number`)
- `text` (text)
- `sort` (text, optional): What the column sorts this cell by, in place of its text, such as seconds for a time. Sorted by number when every cell's is one.
- `tone` (one of `ok`, `warn`, `bad`, `info`, `idle`, optional): The color of a `badge`, or of the text of any other kind.
- `request` (an `action`, optional): What a `link` cell sends when clicked.

### `typed-row`

One row of typed cells, with its own buttons.

- `cells` (a list of `typed-cell`)
- `key` (text, optional): Names the row, such as for ticking it.
- `actions` (a list of `action`): The row's buttons: the first is shown at the end of the row, and the rest are under ⋯.
