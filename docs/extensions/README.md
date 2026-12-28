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

Before your agent makes or changes an extension, or adds a setting, it checks in this order:

1. A setting, a preset, or a command: `mozaic setting` lists every setting with what it takes.
2. An extension that already does the job: it changes that one in your copy, which you can send back with Make a PR…. To make it work differently, add a setting for your way and keep today's behavior as the default. Two people who want different things get one extension with a setting, not two.
3. One in a store: your agent tells you and offers to add it with `mozaic ext add <repo>`, instead of building. `mozaic guide` lists every store's extensions.
4. Only then, a new extension, for a job nothing does yet.

Each time it tells you what it found, such as the setting and the value it would set or the extension it would add the feature to, recommends that route, and asks before it changes anything.

Extensions in the window, or `mozaic ext list`, shows what each installed extension does. `mozaic guide` prints what your agent reads first: how to build one and a line for each extension, and `mozaic guide <name>` prints one in full, such as its facts, requests, queries, and settings. `mozaic guide tables` prints the tables a `mozaic.toml` can hold, and `mozaic guide blocks` the [blocks an app can draw](blocks.md), both made from Mozaic's `wit/ui.wit`. `mozaic guide recipes` lays out, block by block, the pages you'll make most: a pull request tour, a review, a prototype, an extension prototype (the extension in its real places, which your agent shows you before it builds a new extension), a status panel, and a list and detail app.

## From an idea to a pull request, or the store

Every extension's page in Extensions lists the steps it has been through, so you can see what comes next.

**Changing one of Mozaic's.** Pick a built-in extension and choose **Change it with your agent…**. Mozaic copies it, says **Your copy**, and opens a workspace where your agent makes the change and Mozaic rebuilds on every save.

![An extension's page: what it adds, and Change it with your agent…](../images/extensions/change-page.png)

When it builds and its tests pass, the page shows **Your change**: seven steps from **Copy made** to **Merged into Mozaic**. **Make a PR…** has your agent review the change and open the pull request, from your fork when you can't push to Mozaic's repository. The step then reads **PR open**, and **Open on GitHub** goes to it.

![Your change: the steps, and Make a PR… under them](../images/extensions/change-steps.png)
![The same steps once the pull request is open: PR open, and Open on GitHub](../images/extensions/change-pr-open.png)

When a maintainer asks for changes, the step says **Changes asked** and the Inbox says so too. **Ask your agent to answer them** drafts a reply to each comment. Nothing is posted until you choose **Post** on it; you can edit a draft first, or **Skip** it.

![The step reading Changes asked, with Ask your agent to answer them under the steps](../images/extensions/change-asked.png)

Once it's merged and Mozaic ships it, your copy goes to the Trash on its own and Mozaic's runs again. If Mozaic ships a newer version while you still have a copy, its page says so and **Merge with your agent** takes it in. To drop your change instead, **Undo your changes…** under ⋯ moves your copy to the Trash.

![Undo your changes: your copy moves to the Trash and the built-in extension runs again](../images/extensions/change-undo.png)

**Making a new one.** **New extension** under the list starts one from a template. Your page has its own steps, ending at **List it in the store…**, which has your agent make it ready and open the pull request that lists it. [Get yours listed](store.md#get-yours-listed) says what it checks.

![A new extension's page: its steps, and List it in the store…](../images/extensions/store-on-its-way.png)

## In the window

| To | Do this |
|---|---|
| See what an extension does | Open **Extensions** in the right sidebar and pick it; **For extension authors ›** has what others can build on |
| Change a built-in | **Change it with your agent…** on its page |
| Make a new one | **New extension** under the list |
| Use someone else's | the **Store** tab at the top of Extensions lists shared ones, each with **Add…**; **Add from a git URL…** under the list takes any link; the [store](store.md) says how to get yours listed |
| Undo your change | **Undo your changes…** under ⋯ on its page |
| Send your change back | **Make a PR…** on its page; after you've kept a change for a week, Mozaic quietly suggests it in the Inbox |

Every flow and its command line equivalent: [reference](reference.md#the-three-flows).

## What an extension is made of

An extension is a folder with up to three layers. Many need only the first.

1. **A manifest and settings:** `mozaic.toml` and a WIT file say what it adds (panels, ⌘P commands, sidebar apps, menu items, themes, tools for your agent) and which settings people can change. A theme is nothing more.
2. **Facts and folds:** what it records about the world, and small WebAssembly functions that turn those facts into what its panels show.
3. **A reactor,** when it has to act: run a program, watch files, notify, or open panels. Mozaic shows people the abilities a reactor's code was built to use before they install it. That list is read from the compiled wasm and isn't enforced: extensions aren't sandboxed and run with the user's rights (see the [threat model](../threat-model.md)).

When you build a `mozaic_ui` block in Rust, write the fields you set and end with `..Default::default()`, so a field Mozaic adds later never stops your extension building.

Each layer in full: [reference](reference.md#what-an-extension-is-made-of).

Tune-ups counts, by name only, which of your extension's tools, panels, and ⌘P commands people use, and suggests dropping what sits unused for 30 days, so give them plain names and ids of up to 40 characters.

Tune-ups reads the web only when you switch on Read what's new in its settings, once a week, and then only https pages on Anthropic's sites, a few paper sites, and the hosts you list under Sites it may read; it never reads your extension's pages unless you list their host, and a Claude that sees only the page text and nothing of yours summarizes them.

Give your extension an `ABOUT.md` beside its `mozaic.toml`: two to four plain sentences on what it does for someone deciding whether to use it. Extensions shows its first sentence under the name on its page, then the first picture from a `screenshots/` folder, then What it adds, one row for each `[[feature]]` in your `mozaic.toml`. [How](reference.md#its-description-and-pictures).

## Templates

`mozaic ext new <name> --template <template>`, or New extension in the window:

| Template | Starts you with |
|---|---|
| `sidebar-app` (default) | An app in a sidebar |
| `data-panel` | A panel of its own |
| `panel` | A panel that is only its facts and what it draws, with no reactor of its own |
| `watcher` | A panel that watches a file you pick, lists its changes, and notifies you |
| `palette-command` | ⌘P commands |
| `block-action` | An item in a command's ⋮ menu |
| `claude-tool` | Tools your agent can call |
| `preset` | Settings, and presets that switch them |
| `theme` | Colors only |

## More

- [Versions and upcasters](reference.md#changing-a-shape-versions-and-upcasters): changing the shape of what an extension records.
- [Testing](reference.md#testing): testing folds and reactors, and the lints. In a test, `mozaic_test::reads_well(&blocks)` runs the design check on a panel query's blocks, so your tests see the same notes `sketch_show` and `mozaic lint` give; the data-panel template does.
- [Budgets](reference.md#budgets): the fuel and memory each call may use.
