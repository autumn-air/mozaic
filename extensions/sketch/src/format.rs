use std::fmt::Write;

use mozaic_ui_shapes::{Shapes, every_block};

use crate::{LARGEST, MOST_BLOCKS};

const INTRO: &str = r#"# Sketch files

A sketch is a JSON file of Mozaic's blocks, which a Sketch panel draws and draws again each time the file is saved. Show one with `sketch_show`: give it the file's absolute `path`, or the JSON itself as `sketch`, which Mozaic saves as a recent sketch, answering where. Change the sketch by editing that file. `sketch_show` and the panel's banner name each problem at its place in the file, such as `blocks[3].facts.title`.

Name a sketch file `<name>.sketch.json`. A project keeps its sketches in `.mozaic/sketches/`.

## The file

```json
{
  "sketch": 1,
  "title": "How a right-click reaches an extension",
  "blocks": [
    { "markdown": "A right-click asks every extension's **selection actions**." },
    { "graph": { "label": "The path", "nodes": [
      { "id": "click", "label": "Right-click", "detail": "in any panel" },
      { "id": "menu", "label": "Text menu" }
    ], "edges": [{ "from": "click", "to": "menu" }] } },
    { "table": { "columns": ["Step", "Where"], "rows": [["Right-click", "TextMenuHost"], ["Send", "sentTo"]] } },
    { "code": { "text": "[[selection-action]]\nlabel = \"Prompt…\"", "language": "toml" } }
  ]
}
```

- `sketch`: 1, the format's version. It can be left out.
- `title`: the panel's name. Left out, it's the file's name.
- `kind`: `"extension-prototype"` for the extension you propose, shown in the places it would live; `icon` and `places` go with it. Left out, it's an ordinary sketch.
- `blocks`: what the panel draws, top to bottom.
"#;

const BLOCKS: &str = r#"
## Blocks

Each block is an object naming one block and holding what it draws, such as `{ "heading": "Health" }` or `{ "code": { "text": "fn main() {}", "language": "rust" } }`. An `"id"` beside the name names the block, such as `{ "id": "ports", "facts": { … } }`.

Write names as they're written here, such as `fold-in-front`. A field left out is filled where it can be: an optional one is left empty, a list is empty, true or false is false, a number is 0, and a choice is its first. Text can't be left out. A `payload` can be written as an object, and text as a number. Anything Mozaic doesn't know is a problem, and a block with a problem isn't drawn until it's fixed.

Buttons send their `request`, named in full such as `mozaic:file/show`, on the sketch's panel unless `strm` names another.
"#;

const DESIGN: &str = r#"
## Design notes

Mozaic also checks how a sketch reads. `sketch_show` and `sketch_check` answer a design note, whose message starts `design:`, for each thing that draws but reads badly, at its place in the file and saying what reads better. Only you are told: the panel shows no banner for them. The sketch draws anyway, and the check reads its first 150 blocks. They name:

- a heading or a bold first line written in Markdown, where a `section` folds what's under it and takes its level from where it sits, and a table written in Markdown, where a `table` lines up;
- a sentence, a button named after a file, then code, or a `card` with a file's `path` holding its code, where an `excerpt` numbers the lines and opens the file at them, and a facts card of short numbers, where a `stats` row reads at a glance;
- a code block with no `language`, a button named after a path, a second `headline` or main button (a `primary`, or an `action` with `emphasis` `primary`), more than 7 buttons in a row, a fold inside a fold inside a fold, and a lone `action` or `ask` button at the end of a section, where the section's own `actions` show it on the heading even while folded;
- a section title over 56 letters, a table cell over 90, a badge over 24, Markdown over 600 letters in one block, and a picture whose `alt` repeats its `caption`;
- a question, a `tabs` or `choice` with a `state`, with fewer than 2 options, and tabs with more than 4 or with no option whose label says (recommended); and an `options` block with fewer than 2 or more than 4 options, or no `recommended`.

Recipes lay out the pages you'll make most, block by block: a pull request tour, a review, a prototype, an extension prototype, a status panel, and a list and detail app. Read one with `catalog_guide` named `recipes`, or `mozaic guide recipes`, before you draw a page of that kind.

To see what you drew, call `sketch_see` with the sketch's path once it's shown: it answers two pictures of its panel, at the panel's width and at a sidebar's 280 points, each a PNG you can read, so you see what the person sees, narrow panels included.
"#;

const REMEMBERING: &str = r#"
## Picks that are remembered

A checklist, a dropdown, or tabs can remember what you pick, so the sketch draws it that way again after a restart and a click draws at once. Give it a `state` name, and Mozaic keeps the value under that name for this file:

```json
{
  "state": { "ready": ["redirect"], "env": "dev" },
  "blocks": [
    { "picks": { "state": "ready", "label": "Ready when", "many": true, "options": [
      { "value": "redirect", "label": "Sign-in redirects", "description": "No loop back to the sign-in page" },
      { "value": "health", "label": "Health is green" }
    ] } },
    { "choice": { "state": "env", "label": "Environment", "options": [
      { "value": "dev", "label": "Dev", "blocks": [{ "text": "The local stack" }] },
      { "value": "prod", "label": "Prod", "blocks": [{ "text": "Real data" }] }
    ] } }
  ]
}
```

- `picks` (with `state`): options picked with checkboxes, or radio buttons unless `many` is true. Its `label` and each option's `description` can be left out.
- `choice` and `tabs` (with `state`): a dropdown or a row of tabs, one option picked. An option's `blocks` are drawn right after the block while that option is picked, so tabs and dropdowns switch what the sketch shows.
- `options` (with `state`): 2 to 4 choices drawn as cards side by side, or one under another when the panel is narrow, one picked by clicking it. Each option has `says`, `pros`, `cons`, and a `picture`, written with its `path` and `alt` as an `image` is; `recommended` and `built` name the option marked Recommended and the one built now, and the pick sent is marked (recommended) when it's that one. Its options' `blocks` work as a choice's do.
- `state` at the top: what each name holds before anyone has picked: a list of option values for `picks`, one option's value for `choice` and `tabs`. Left out, `picks` starts with nothing picked and `choice` and `tabs` with their first option.
- Every name in the top `state` must be some block's `state`, and a block's options are all it can remember.

A `picks`, `choice`, or `tabs` written without `state` is the plain block, whose `sent` request you write yourself.

### Notes and Send my picks

Every block with a `state` is followed by a Note field, three lines that keep what the person types, so they can say why or what they'd change. When a sketch you made from a terminal has at least one block with a `state`, Mozaic ends it with a Send my picks button, which sends every pick, in order, with its note, to you as a prompt such as:

```
My picks in “Seven design calls”:
1. Long command output: A · The last lines (recommended)
2. Status on the List's rows: B · A second line. Note: only for terminals
```

Once sent, the button is replaced by a line saying what was sent, what the agent did with it (started on it, added it to the turn it was in, or will read it after its current turn), and when (the window shows the time in the Mac's time zone), with a chip for the terminal, which stays where it is. The send buttons and this line show on the review, the last step, only. When the person changes a pick or a note after that, the button comes back as Send N changes and sends only what changed, each with the pick it replaces, such as `changed from A to B`. A Send and close button beside it sends the same and then closes the panel; the sketch stays in Recent sketches and shows the same line when it is opened again.

### Drafts the person can edit

When an option's blocks show text that would go out as it is, such as a comment to post, write it as an `ask` with `draft` true instead of `markdown`. It shows as text right under the option, outside the sample frame that holds the option's other blocks, and a click turns it into a box with the text in it; clicking away keeps the words and Escape puts back the words from before the edit. What the person writes is sent with the pick: the picks message gives their wording in place of the draft, marked (edited), so post exactly that. A draft left as written isn't marked. Write it in the option's blocks, with `open-text` the draft and the `asked` below, which Mozaic fills in:

```json
{ "ask": { "label": "Comment", "draft": true, "open-text": "Should this ask the server first?", "asked": { "request": "mozaic:sketch/draft", "payload": {}, "field": "text", "placeholder": "Your wording" } } }
```

So give every choice you want an answer to a `state`, put a `heading` above it that says the question (a leading number such as `2. ` is dropped), write each option's `label` so it reads alone, and expect the picks to arrive as a prompt. You add neither button: don't write your own Send or note buttons.

### Prototypes and panels

There are two kinds of sketch. A **panel** has no `state`, and is drawn as a page, top to bottom. A **prototype** has at least one `picks`, `choice`, `tabs`, or `options` with a `state`, and asks one question at a time, as your own questions to the person do:

- A row over it has a chip for each question, marked once answered, and a last one for the review. The person can jump to any of them.
- A question is the blocks since the one before it, then its options listed with each `label` and `description`, then the blocks of the option picked, then the Note field, then Back and Next.
- The review lists each question with what was picked and its note, then any blocks after the last question, then Send my picks.

So write each decision as a `heading` and a sentence saying what is being decided, followed by its `options`, or its `picks`, `choice`, or `tabs`. An `options` question is drawn as its cards, not listed. An option's `blocks` are its preview, shown while it is picked, so put the picture or the explanation of that option there, not above the question. Blocks before the first question show on its step, and blocks after the last show on the review. Give a question a short `label`, since it names its chip, or it takes its heading. Settings → Files and sketches → Prototypes can switch a person to every question at once.

## Extension prototypes

A prototype of an extension you propose is the extension's real places on stand-in data, shown after your questions and before you write any code. Set `"kind": "extension-prototype"` and list `places`; leave out the top-level `blocks`:

```json
{ "kind": "extension-prototype", "title": "Port chips", "icon": "server", "places": [
  { "in": "panel", "blocks": [{ "text": "web on 4201" }] },
  { "in": "rail", "title": "Ports", "side": "right", "blocks": [{ "text": "web" }] },
  { "in": "inbox", "title": "web stopped listening", "detail": "4201", "severity": "warn" },
  { "in": "palette", "entries": [{ "label": "Show ports", "detail": "opens the Ports panel" }] },
  { "in": "selection", "entries": [{ "label": "Explain port", "detail": "says what listens on it" }] },
  { "in": "settings", "entries": [{ "label": "Poll every", "detail": "seconds between checks", "value": "5", "kind": "number" }] }
] }
```

- `title` names the extension; every place is named with Prototype after it. `icon` is a named icon, such as `server` or `sketch`, that the rail app wears.
- `in` is `panel` (on the canvas), `rail` (docked on `side` `left` or `right`, `right` when left out), or `inbox` (a line, with its `title`, `detail`, and `severity` of `info`, `warn`, or `bad`), or `palette` (entries in ⌘P, each with a `label` and a `detail`, listed under Prototype; pressing one only says it is a sample), or `selection` (right-click actions, each with a `label` and a `detail`, in a Prototype submenu on anything you right-click; they only say they are a sample), or `settings` (rows in a Settings tab named for the prototype, each with a `label`, a `detail`, the `value` it shows, and a `kind` of `toggle`, `choice` (with its `options`), `number`, or `text` for the control it is drawn as, switched off; with no `kind` the value is drawn as words; they are saved nowhere). A prototype needs a panel or a rail app, whose bar holds Build it and Drop it. Drop it and Build it also take its ⌘P entries and right-click actions and settings tab away. A panel and a rail app each have `blocks`, and may have a `title` of their own. List several `rail` places for several apps: each docks on its `side` with its own `icon` when it names one, and the file's `icon` when it doesn't.
- `sketch_show` opens every place together. The panel and the rail app have a Prototype bar in place of the Claude bar, and the bar holds Build it and Drop it. The person comments with threads on the places, which reach you as they are written.
- Build it tells you `Build it: the prototype in <path> is approved.` and closes every place; Drop it tells you it was dropped and closes every place. Build only when Build it arrives. Show the prototype again after you change the file: a place it no longer lists closes.

`mozaic guide recipes extension-prototype` has the shape.

## Buttons that run in a terminal

A button can't know a terminal's panel, so it names a folder. Give an `action`, `primary`, `back`, or `ask` a `terminal`, such as `"~/source/acme/acme-stack"`: its request goes to the terminal open in that folder, or in a folder inside it, in the sketch's own workspace first. Without a terminal there, a button of `mozaic:agent/prompt` is still drawn: pressing it starts a Claude beside the sketch and sends it the text, as Settings → Your agent says. Any other button isn't drawn and the banner says so, and it's drawn once one opens.

```json
{ "terminal": "~/source/acme/acme-stack", "blocks": [
  { "action": { "label": "Restart finance-ui", "request": "mozaic:terminal/run", "payload": { "command": "acme restart finance-ui" } } },
  { "ask": { "label": "Ask Claude to…", "asked": { "request": "mozaic:agent/prompt", "payload": {}, "field": "text", "placeholder": "fix the sign-in loop" } } }
] }
```

- `terminal` at the top is the terminal for every button whose request is `mozaic:terminal/…` or `mozaic:agent/…`. A button's own `terminal` wins, and a button that already has a `strm` can't have one.
- `mozaic:terminal/run` types its `command` into the terminal's shell. `mozaic:agent/prompt` sends the typed text, as `text`, to the Claude in that terminal; its `cwd` is the terminal's folder unless the payload gives one.

### Buttons that call an extension, and the first press

A button can also call any installed extension's request, named in full, such as `mozaic:git/switch-branch` with its `payload`; `mozaic guide` and `mozaic ext list` say what each one takes. It goes to that extension as if the person had pressed its own button, so a panel can do what an extension does without being one.

In a sketch you drew, or one that came with a project, a button that runs something may ask first, in a card right under the button: "This panel wants to run <the command or request>." with Run once, Always allow this button, and Cancel. In a sketch you drew, the person's Auto mode setting decides at each press: on Auto, what only reads and small changes on this computer run at once, what sends something out or destroys it asks, and once you have read text someone else wrote, a change asks too. A change also asks when Mozaic didn't see you write that version, so after you edit a sketch's file yourself, show it again with `sketch_show`. So draw a button for one plain thing: `git status` runs, and a command that pipes, chains or calls a script is judged and may ask. Always allow isn't offered for a button that destroys something. A web address, in a button, a link, or a `web` block, opens at once until you have read text someone else wrote, and asks after that. Always allow is remembered for that sketch file and that exact button: its request, its payload and its terminal, so a button you change asks again. A button can't press, answer or allow another. A sketch that came with a project always asks. Your own kept sketches (in the `sketches` folder of the settings folder) never ask. These never ask in any sketch: `mozaic:sketch/…` requests, showing a file (`mozaic:file/show`, `mozaic:file/open-at`), and, in a sketch you drew, `mozaic:agent/prompt`. A sketch that came with a project asks before it prompts the agent too.

A sketch that asks nothing, with no `picks`, `choice`, `tabs`, or `options` that names a `state`, looks like a plain panel: no tinted bar, no Live dot, no Send my picks.
"#;

const PICTURES: &str = r#"
## Pictures
An `image` shows a picture from a file: `{ "image": { "path": "shots/bar.png", "alt": "The sketch bar over a drawing", "caption": "Claude's sketch, tinted", "width": 480 } }`. Only `path` and `alt` are needed, and `alt` says what the picture shows for people who can't see it.
- `path` is a PNG, JPEG, GIF, or SVG file of at most 5 MB, relative to the sketch file, or a full path. It must be inside the sketch file's folder or its project, the repo it belongs to, and it can't go through a link. For a sketch from `sketch_show`'s `sketch` JSON, that folder is Mozaic's own, so save the pictures in the project and name them by full path, or save the sketch file yourself beside its pictures and show its `path`.
- The picture is drawn as wide as the panel, and never larger than it is, unless `width` gives a width in pixels. Click it to open it full size. An SVG is drawn as a picture, so it runs no script.
- A missing, oversized, or misplaced file is named in the banner at its `path`, and the picture isn't drawn. A sketch shows its first 24 pictures, 20 MB in all, and draws again when its own file is saved, not when a picture's changes.
"#;
fn grouped(number: usize) -> String {
    if number < 1000 {
        number.to_string()
    } else {
        format!("{},{:03}", grouped(number / 1000), number % 1000)
    }
}

pub fn format(shapes: &Shapes) -> String {
    let mut text = String::from(INTRO);
    let _ = writeln!(
        text,
        "\nA sketch draws its first {} blocks, and a file is at most {} KB.",
        grouped(MOST_BLOCKS),
        LARGEST / 1024
    );
    text.push_str(BLOCKS);
    text.push_str(DESIGN);
    text.push_str(REMEMBERING);
    text.push_str(PICTURES);
    text.push_str(&every_block(shapes));
    text
}

#[cfg(test)]
mod tests {
    use mozaic_ui_shapes::shapes;

    use super::*;

    #[test]
    fn the_format_says_every_choice_gets_a_note_and_the_picks_arrive_as_a_prompt() {
        let text = format(shapes());
        assert!(text.contains("### Notes and Send my picks\n"));
        assert!(text.contains("followed by a Note field"));
        assert!(text.contains("Send my picks button"));
        assert!(text.contains("Send N changes"));
        assert!(text.contains("A Send and close button"));
    }

    #[test]
    fn the_format_names_a_prototype_and_a_panel_and_how_to_write_a_question() {
        let text = format(shapes());
        assert!(text.contains("### Prototypes and panels\n"));
        assert!(text.contains("A **prototype** has at least one"));
        assert!(text.contains("A **panel** has no `state`"));
        assert!(text.contains("An option's `blocks` are its preview"));
    }

    #[test]
    fn the_format_names_an_extension_prototype_its_places_and_build_it() {
        let text = format(shapes());
        assert!(text.contains("## Extension prototypes\n"));
        assert!(text.contains("\"kind\": \"extension-prototype\""));
        assert!(text.contains("`panel` (on the canvas), `rail`"));
        assert!(text.contains("Build only when Build it arrives"));
    }

    #[test]
    fn the_format_is_sketchs_own_sections_then_every_block() {
        let text = format(shapes());
        assert!(text.contains("its first 2,000 blocks"));
        assert!(text.contains("## Design notes\n"));
        assert!(text.contains("`mozaic guide recipes`"));
        assert!(text.contains("`sketch_see`"));
        assert!(text.contains("## Picks that are remembered\n"));
        assert!(text.contains("## Pictures\n"));
        assert!(text.contains("## Buttons that run in a terminal\n"));
        assert!(text.contains("### Buttons that call an extension, and the first press\n"));
        assert!(text.contains("Always allow this button"));
        assert!(text.ends_with(&every_block(shapes())));
    }
}
