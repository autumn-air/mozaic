# Building Mozaic extensions

Everything in Mozaic beyond windows and shells is an extension: the terminal's blocks, git, the agent's interface, the canvas, even the Extensions app. Most extensions are made by asking your agent.

This page is the short version. The [reference](reference.md) has every detail your agent or you will need, and the [walkthrough](walkthrough.md) builds one step by step.

## Ask your agent

```
@ make an extension that shows my open pull requests in a sidebar
@ add a ⌘P command that restarts the dev server
@ make git's branch chip show how far ahead of main I am
@ the build failed, fix it
```

Your agent finds the extension that already does the job, or starts a new one from a template. It writes the code, and Mozaic rebuilds and loads the extension on every save. Each extension it makes is a tool it can use next time.

## Build on what's there

Before you or your agent makes or changes an extension, or adds a setting, find what already does the job, in this order:

1. A setting, a preset, or a command: `mozaic setting` lists every setting with what it takes.
2. An extension that already does the job: change that one in your copy, which you can send back with Make a PR…. To make it work differently, add a setting for your way and keep today's behavior as the default. Two people who want different things get one extension with a setting, not two.
3. One in a store: add it with `mozaic ext add <repo>`, instead of building. `mozaic guide` lists every store's extensions.
4. Only then, a new extension, for a job nothing does yet. Another agent, for example, is a provider for the agent extension, not a second agent extension.

Each time your agent tells you what it found, such as the setting and the value it would set or the extension it would add the feature to, recommends that route, and asks before it changes anything.

For a new extension, your agent asks its questions, then shows a prototype before writing any code: a sketch whose `kind` is `extension-prototype`, which opens the extension's real places on stand-in data, each marked Prototype: its panel on the canvas, its app in the rail with its own icon, and its Inbox lines. Each panel and app has a Prototype bar with **Build it** and **Drop it**, which each close every place. You comment on the places with threads, as on anything else, and each comment reaches your agent. It revises the prototype and builds only when you press Build it. `mozaic guide recipes extension-prototype` has the shape. A status-bar item and a theme colour can't be places yet, so a prototype draws them inside a panel.

Extensions in the window, or `mozaic ext list`, shows what each installed extension does. `mozaic guide` prints what your agent reads first: how to build one and a line for each extension, and `mozaic guide <name>` prints one in full, such as its facts, requests, queries, and settings. `mozaic guide tables` prints the tables a `mozaic.toml` can hold, and `mozaic guide blocks` the [blocks an app can draw](blocks.md), both made from Mozaic's `wit/ui.wit`. `mozaic guide recipes` lays out, block by block, the pages you'll make most: a pull request tour, a review, a prototype, an extension prototype (the extension in its real places, which your agent shows you before it builds a new extension), a status panel, and a list and detail app.

## Use as little code as the job needs

For something new of your own, your agent takes the first of these that does the job:

| Shape | What it takes | What it covers |
|---|---|---|
| A setting that's already there | No extension | Picking an installed theme or font, how your terminals and canvas behave, keys (Settings, Keyboard Shortcuts), and a set of values you switch between, kept with Save as preset… in Settings |
| A manifest-only extension | `mozaic.toml` and a WIT file that says what it is. No `Cargo.toml`, nothing to compile | Color themes of your own (`[[theme]]`, from the `theme` template), and reading more kinds of file as Markdown (`[[viewer]]` with no `request`) |
| Code | Rust, built to WebAssembly | Everything else: panels, apps, ⌘P commands, menu items, tools for your agent, `mozaic <name>` commands, keeping a record, watching files, running programs, and settings and presets of your own |

A reading view that needs no code is a `mozaic.toml` with this in it, beside a `wit/notes.wit` that has a doc comment and `package me:notes@0.1.0;`:

```toml
[[viewer]]
title = "Read"
types = ["mdx"]
```

A file of those types then offers **Read** beside Edit, unless an extension installed before yours already reads that type.

## From an idea to a pull request, or the store

Every extension's page in Extensions lists the steps it has been through, so you can see what comes next.

**Changing one of Mozaic's.** Pick a built-in extension and choose **Change it with your agent…**. Mozaic copies it, says **Your copy**, and opens a workspace where your agent makes the change and Mozaic rebuilds on every save. For one you downloaded, listed under **Downloaded**, the same button asks first, then makes [your own copy from its author's source](store.md).

![An extension's page: what it adds, and Change it with your agent…](../images/extensions/change-page.png)

When it builds and its tests pass, the page shows **Your change**: seven steps from **Copy made** to **Merged into Mozaic**. **Make a PR…** has your agent review the change and open the pull request, from your fork when you can't push to Mozaic's repository. The step then reads **PR open**, and **Open on GitHub** goes to it.

![Your change: the steps, and Make a PR… under them](../images/extensions/change-steps.png)
![The same steps once the pull request is open: PR open, and Open on GitHub](../images/extensions/change-pr-open.png)

When a maintainer asks for changes, the step says **Changes asked** and the Inbox says so too. **Ask your agent to answer them** drafts a reply to each comment. Nothing is posted until you choose **Post** on it; you can edit a draft first, or **Skip** it.

![The step reading Changes asked, with Ask your agent to answer them under the steps](../images/extensions/change-asked.png)

Once it's merged and Mozaic ships it, your copy goes to the Trash on its own and Mozaic's runs again. If Mozaic ships a newer version while you still have a copy, its page says so and **Merge with your agent** takes it in. To drop your change instead, **Undo your changes…** under ⋯ moves your copy to the Trash.

![Undo your changes: your copy moves to the Trash and the built-in extension runs again](../images/extensions/change-undo.png)

Every other flow, such as taking in a newer built-in version or adding someone else's extension, in the window and on the command line: [the three flows](reference.md#the-three-flows).

**Making a new one.** **New extension** under the list starts one from a template. Your page has its own steps, ending at **List it in the store…**, which has your agent make it ready and open the pull request that lists it. [Get yours listed](store.md#get-yours-listed) says what it checks.

![A new extension's page: its steps, and List it in the store…](../images/extensions/store-on-its-way.png)

## What an extension is made of

An extension is a folder with up to three layers. Many need only the first.

1. **A manifest and settings:** `mozaic.toml` and a WIT file say what it adds (panels, ⌘P commands, sidebar apps, menu items, themes, tools for your agent) and which settings people can change. Most of what it adds points at functions, which need the next layers; a theme or a Markdown reading view is nothing more than this.
2. **Facts and folds:** what it records about the world, and small WebAssembly functions that turn those facts into what its panels show.
3. **A reactor,** when it has to act: run a program, watch files, notify, or open panels. Extensions aren't sandboxed and run with your rights (see the [threat model](../threat-model.md)); [what Mozaic shows before adding one](store.md#install-one) is on the store page.

Each layer in full: [reference](reference.md#what-an-extension-is-made-of).

Tune-ups counts, by name only, which of your extension's tools, panels, and ⌘P commands people use, and suggests dropping what sits unused for 30 days, so give them plain names and ids of up to 40 characters.

Tune-ups reads the web only when you switch on Read what's new in its settings, once a week, and then only https pages on Anthropic's sites, a few paper sites, and the hosts you list under Sites it may read; it never reads your extension's pages unless you list their host, and a Claude that sees only the page text and nothing of yours summarizes them.

Give your extension an `ABOUT.md` beside its `mozaic.toml`, saying what it does, with a picture or two: [its description and pictures](reference.md#its-description-and-pictures).

## Templates

`mozaic ext new <name> --template <template>`, or New extension in the window:

| Template | Starts you with |
|---|---|
| `sidebar-app` (default) | An app in a sidebar |
| `data-panel` | A panel of its own |
| `panel` | A panel that is only its facts and what it draws, with no reactor of its own |
| `watcher` | A panel that watches a file you pick, lists its changes, and notifies you |
| `palette-command` | ⌘P commands |
| `block-action` | An item in a command's ⋮ menu, with `[[stream-menu]]` |
| `claude-tool` | Tools your agent can call, each a `[[tool]]` |
| `preset` | Settings, and presets that switch them |
| `theme` | Colors only, with no code |

## Read one that does your kind of job

Mozaic's own extensions are the worked examples. If one already does your job, change it (above). If yours is a new job, start from a template and read the one nearest to it:

| Your extension should | Start from | Then read |
|---|---|---|
| Keep a list in a sidebar app, and notify | `sidebar-app` | [attention](../../extensions/attention/), the Inbox |
| Show a panel of its own, perhaps with tools your agent can call | `data-panel` or `panel` | [web](../../extensions/web/), the smallest, or [diagram](../../extensions/diagram/) |
| Watch files | `watcher` | [sticky](../../extensions/sticky/), notes that reload when their file changes |
| Run a program and show what it says on the prompt line | `sidebar-app` | [git](../../extensions/git/) |
| Keep a program running and talk to it | `sidebar-app` | [language-servers](../../extensions/language-servers/) |
| Add actions to a command's ⋮ menu or to what you select | `block-action` | [threads](../../extensions/threads/) |
| Add ⌘P commands and a `mozaic <name>` shell command | `palette-command` | [ask-and-run](../../extensions/ask-and-run/) |
| Change colors, layout, or settings | `theme` or `preset` | [canvas](../../extensions/canvas/) |
| Connect another agent | `sidebar-app` | [claude](../../extensions/claude/), a provider for the agent extension |

agent, tune, and catalog are far bigger than the rest, so they're hard places to learn from. `mozaic guide <name>` prints what any of them records, does when asked, answers, and adds.

## Write a script engine

Your agent can write one script that calls many of Mozaic's tools (`mozaic_run_script`). It is JavaScript, which Mozaic runs itself. An extension can add another language: it ships an engine, a wasm file that reads a script, runs it, and asks Mozaic for each tool.

In `mozaic.toml`:

```toml
[[script-engine]]
language = "lines"
file = "lines.wasm"
description = "One call a line: a tool's name, a space, and its arguments as JSON. The answer of the last line is the result."
```

`language` is what your agent passes: a lowercase name of letters, digits, and dashes, other than `javascript` or `js`. `file` is a path inside your extension's folder, at most 64 MB, and you commit it: Mozaic doesn't build it. `description` is all your agent knows about your language, so say how a script is written, how it calls a tool, and what it returns. Your agent sees the first 300 characters.

The engine is a [wasm component](https://component-model.bytecodealliance.org/) of this world, [`engines/script.wit`](../../engines/script.wit):

```wit
package mozaic:script@0.1.0;

world engine {
  record failure {
    message: string,
    line: option<u32>,
  }

  import call: func(tool: string, arguments: string) -> result<string, string>;

  export run: func(script: string) -> result<string, failure>;
}
```

- `run` gets the script your agent wrote. Return the script's result as JSON text: `null` reads as "Nothing.", a string as its text, and anything else as the JSON. A `failure` says why it stopped, and at which line, counting from 1.
- `call` takes a tool's name, as your agent knows it, without any `mcp__mozaic__` before it, and its arguments as a JSON object. It answers JSON text, or the reason the call didn't happen. Raise that in your language so a script can handle it or stop on it.
- `call("describe", "\"tool_name\"")` answers a tool's description and its argument and answer schemas.
- A tool that changes something answers `{"waiting": ...}`. Nothing has changed: Mozaic writes the call down and asks about the whole list after `run` returns. If `run` fails, the list is dropped.

Your engine gets the sandbox the built-in one has: a new instance for each script, WASI with no folders, no network, and no environment variables, nothing to read on stdin and nowhere to write stdout, and no other imports. An engine that imports anything else is refused. It has the same limits: 10 seconds, counting its own start-up; 128 MB, counting all its memories and tables together; 100 calls; and 25,000 characters of result. A script that reaches one ends, and you can't catch it.

[`engines/lines`](../../engines/lines/) is a whole engine in Rust, built with `wit-bindgen` for `wasm32-wasip2`, which makes a component by itself:

```bash
cargo build --release --target wasm32-wasip2 --manifest-path engines/lines/Cargo.toml
```

`scripts/build-example-engine` builds it into `fixtures/engines/lines.wasm`, which Mozaic's tests run. Its lines that start with `!` are there for those tests.

Mozaic compiles your engine the first time a script uses it and keeps that in its own cache, so the first run after a change is slower. `mozaic ext lint` finds a language name that isn't one, a second engine for a language, and a file that isn't in the folder. If two extensions offer one language, neither runs, and the error names both.

An engine from an extension someone added with `mozaic ext add` runs only once they have confirmed it: by answering the add or the update at a terminal, or with `mozaic ext tools <name>`. A change to the file, the language, or the description needs it again, and `--yes` doesn't confirm it. Because Mozaic can't check that such an engine does what the script says, a session that runs one counts as having read text someone else wrote. Its changes are asked about, and the card names your extension.

## More

- [Versions and upcasters](reference.md#changing-a-shape-versions-and-upcasters): changing the shape of what an extension records.
- [Testing](reference.md#testing): testing folds and reactors, and the lints. In a test, `mozaic_test::reads_well(&blocks)` runs the design check on a panel query's blocks, so your tests see the same notes `sketch_show` and `mozaic lint` give; the data-panel template does.
- [Budgets](reference.md#budgets): the fuel and memory each call may use.
