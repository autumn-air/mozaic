# Your new panel: Tally

This folder is a new panel extension of yours, made from the panel template. Right now it is the template's example: a panel with a button that adds a line to a list. Change it into the panel you want.

## Rule one: build on what's there

Before you build an extension or add a setting, check whether an installed extension or one in a store already does this job. `mozaic guide` lists both, made fresh each time, and Mozaic's Extensions app shows what each one adds and offers. If an installed one does, change that one instead with Change it with your agent…. If one in a store does, tell the person and offer to add it with `mozaic ext add <repo>` instead of building.

Use as little code as the job needs. A setting that's already there comes first. Next is an extension with no code, only `mozaic.toml` and a WIT file, which covers color themes (`[[theme]]`, the `theme` template) and reading more kinds of file as Markdown (`[[viewer]]` with no `request`). Panels, apps, ⌘P commands, tools, and settings of its own need code.

## How it fits together

A panel extension is three files and nothing else to write.

- `mozaic.toml`: the panel's title and the query that draws it.
- `panel.wit`: its `facts`, each one something that happened in the panel (its events), and the `view` query. Give each a doc comment. Mozaic makes the rest of the package from this file when it builds: `wit/<name>.wit` is made, so never edit it.
- `src/panel.rs`: `Panel` is the state, one `Fold` method for each fact that updates it, and `view`, which draws the state as `mozaic:ui` blocks.

A button records a fact by sending the request `record-<fact>` with the fact's fields as its payload, as `me:tally/record-line-added` does. A shared reactor Mozaic supplies records it, checking the fields against the fact, so a panel has no reactor of its own, and `view` draws again from the state the new fact changes. The panel's requests and queries are not tools for your agent.

Another extension's live data comes in with an `Include` block, as the template's last block shows the git repo of the terminal beside the panel: `query` is the full name, `on` is `Beside` for that terminal (left out, the panel's own stream), and `args` is the query's arguments as JSON. Mozaic follows the query itself and draws it again whenever its answer changes, so nothing is polled and the panel records no facts for it. Blocks the query answers are drawn as they are, with their buttons sent to the extension that answered, and records are drawn as a table, or as a card when there is one.

A `[[risk]]` in `mozaic.toml` says how risky one of the panel's requests is: `safe`, `changes`, `sends-out`, or `destroys`, with a `reason` if you like. Say it for each button that does more than change the panel's own state.

Facts are kept, so once one is recorded its shape is a promise. Add a new fact rather than changing one.

## The loop

- `mozaic build` in this folder builds it, and Mozaic loads the new build within a few seconds. The first build opens the panel beside your terminal.
- `mozaic test` runs the tests in `src/panel.rs`.
- `ABOUT.md` is what Extensions shows on its page: two to four plain sentences on what the panel does for someone deciding whether to use it.
