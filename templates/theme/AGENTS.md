# Your new extension: Dusk

This folder is a new Mozaic extension of yours, made from the theme template. Right now it is the template's example: a warm dark theme called Dusk. Press ⌘P, pick Themes, and choose Dusk to see it. Change its colors into yours.

## Rule one: build on what's there

Before you build an extension or add a setting, check whether an installed extension or one in a store already does this job. `mozaic guide` lists both, made fresh each time, and Mozaic's Extensions app shows what each one adds and offers. For a setting, look first at the extension that owns the job and its settings (`mozaic setting`). If an installed one does, change that one instead with Change it with your agent…: a different way of doing the same job becomes a setting there, so everyone who uses it gets your way too. If one in a store does, tell the person and offer to add it with `mozaic ext add <repo>` instead of building.

Use as little code as the job needs. A setting that's already there comes first. Next is an extension with no code, only `mozaic.toml` and a WIT file, which covers color themes (`[[theme]]`, the `theme` template) and reading more kinds of file as Markdown (`[[viewer]]` with no `request`). Panels, apps, ⌘P commands, tools, and settings of its own need code.

When it is a new extension, ask your questions, then show a prototype before you write any code: a sketch whose `"kind"` is `"extension-prototype"`, which opens the extension's real places (its panel, its rail app, its Inbox lines) on stand-in data (`mozaic guide recipes extension-prototype` has its shape). The person comments on the places with threads; revise it from their comments, and build only when they press Build it.

## How it fits together

- `mozaic.toml`: the theme, as `[[theme]]`. `id` and `name` are how Mozaic lists it, and `appearance` is `light` or `dark`. `[theme.palette]` gives every color Mozaic draws with, as CSS colors: the window, surfaces, lines, text, the accent, eight named hues, and ok, warn, and bad. `[theme.roles]` is optional: each role colors one part of Mozaic, such as the title bar or a focused panel's border, and one you leave out takes its color from the palette. Canvas's `mozaic.toml` lists every role its themes use. `[theme.terminal]` gives the terminal's 16 ANSI colors, its text and background, the cursor, and the selection. `swatches` names the palette colors workspaces and groups take, in order. One extension can hold several `[[theme]]`s, such as a light and a dark one.
- `wit/dusk.wit`: its package, whose doc comment Extensions shows. A theme is data only: there's no Rust here, so nothing to compile, and `mozaic build` checks the WIT and copies the theme for Mozaic to load. To add requests, facts, or an app later, start from another template and move the theme into its `mozaic.toml`.
- `ABOUT.md`: what Extensions shows on its page as What it does: two to four plain sentences saying what it does for you, written for someone deciding whether to use it. Put pictures in `screenshots/` and add a line `![What it shows](screenshots/name.png "Caption")` for each; keep each small and free of personal names and paths.

## Seeing a change

Mozaic rebuilds this folder each time a file changes and loads the new colors within a few seconds. A theme that doesn't fit what Mozaic expects, such as a palette missing a color, isn't loaded, and the window says why when it reloads.
