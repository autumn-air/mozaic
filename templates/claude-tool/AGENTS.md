# Your new extension: Jot

This folder is a new Mozaic extension of yours, made from the claude-tool template. Right now it is the template's example: Claude in any terminal can call its `jot` tool to keep a note and its `notes` tool to read them back, and the Jot app on the rail shows them. Ask Claude to "jot down that we pinned node to 24", then open Jot. Change it into what you want it to do.

## Rule one: build on what's there

Before you build an extension or add a setting, check whether an installed extension or one in a store already does this job. `mozaic guide` lists both, made fresh each time, and Mozaic's Extensions app shows what each one adds and offers. For a setting, look first at the extension that owns the job and its settings (`mozaic setting`). If an installed one does, change that one instead with Change it with your agent…: a different way of doing the same job becomes a setting there, so everyone who uses it gets your way too. If one in a store does, tell the person and offer to add it with `mozaic ext add <repo>` instead of building.

Use as little code as the job needs. A setting that's already there comes first. Next is an extension with no code, only `mozaic.toml` and a WIT file, which covers color themes (`[[theme]]`, the `theme` template) and reading more kinds of file as Markdown (`[[viewer]]` with no `request`). Panels, apps, ⌘P commands, tools, and settings of its own need code.

When it is a new extension, ask your questions, then show a prototype before you write any code: a sketch whose `"kind"` is `"extension-prototype"`, which opens the extension's real places (its panel, its rail app, its Inbox lines) on stand-in data (`mozaic guide recipes extension-prototype` has its shape). The person comments on the places with threads; revise it from their comments, and build only when they press Build it.

## How it fits together

- `mozaic.toml`: what it adds to Mozaic. Each `[[tool]]` offers one of its requests or queries to Claude by its `function` name; Claude sees the function's doc comment as the tool's description and its parameters as the tool's arguments. `stream` names where it's asked; left out, Claude says which terminal. Claude already reaches its settings, presets, and ⌘P commands through Mozaic's own tools, and its latest records as `mozaic://jot/records`, so those need no tool. `mozaic lint` asks that each query and request be a `[[tool]]`, named by another table, or listed in `not-tools` when Claude has no use for it. `[[section]]` is the app.
- `wit/jot.wit`: its public surface. `facts` are what happens in its job, `folds` names the facts its state is built from, `requests` are what anyone can ask it to do, like `jot`, and `queries` are what anyone can read, like `notes`. Give each a doc comment: Claude reads them, and other extensions build on all of it.
- `src/reactor.rs`: does things and records facts. Here `jot` records a `noted`.
- `src/folds.rs`: state built from its facts, and the answers to its queries. Here `notes` lists the notes newest first and `section` draws the app.
- Facts are kept, so once one is recorded its shape is a promise. Add a new fact rather than changing one, or run `mozaic ext bump`: it bumps the package version, keeps the old shape in `wit/history/`, and stubs the upcaster for you to finish.
- `ABOUT.md`: what Extensions shows on its page as What it does: two to four plain sentences saying what it does for you, written for someone deciding whether to use it. Put pictures in `screenshots/` and add a line `![What it shows](screenshots/name.png "Caption")` for each; keep each small and free of personal names and paths.

## Seeing a change

Mozaic rebuilds this folder each time a file changes and loads the new build within a few seconds. Its page in Extensions says how each build went, with a button that opens the line of any compiler problem. Click Test on that page, or run `mozaic test` here, to build it and run its tests.

## The loop

- `Cargo.toml` names the crate and its dependencies: add a `mozaic-<name>.workspace = true` line for each extension whose types you use.
- `src/lib.rs` pulls in the generated types and registers the folds and the reactor; what you write goes in `src/folds.rs` and `src/reactor.rs`.
- Run `cargo test` here for the quick check, and `mozaic build` to build it as Mozaic does. `mozaic test` builds it and runs its tests the way Test on its page does.
- With Mozaic's tools, `devtools_yours` lists your extensions and how each one's last build went, and `devtools_run_tests` runs one's tests and returns the result.
