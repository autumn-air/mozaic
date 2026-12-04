# Mozaic

Mozaic is an extensible tool host for macOS, for tinkerers and extension authors. It connects new tools with existing ones, and any part of it can be changed or rebuilt.

The extension model is the product. Everything beyond holding windows and running shells is an extension: the terminal's stream, git, Claude, even the Extensions app. You look at what an extension does, change your copy of it (usually with Claude), and build your own. When a change has proved itself, you can offer it upstream so everyone gets it.

![Mozaic: a terminal with commands and an answer from Claude, and a file open beside it](docs/images/mozaic.png)

## What you need

- A Mac with Apple silicon.
- [Rust](https://rustup.rs) through rustup. The repository's `rust-toolchain.toml` picks the version (1.99) and adds the two wasm targets.
- [bun](https://bun.sh), plus node and npm.
- `wasm-tools` and git.
- [Claude Code](https://claude.com/claude-code), signed in, for the parts that use Claude.

Step 3 below checks all of this and offers to install what's missing.

## Build from source

Mozaic isn't shipped as an app yet, so you build it from a clone.

1. Clone it and go in.

   ```
   git clone https://github.com/autumn-air/mozaic.git
   cd mozaic
   ```

2. Install the packages. This also sets up the git hooks.

   ```
   bun install
   ```

3. Check your toolchain. `mozaic doctor` lists what's missing and asks before running each command that installs it; `--yes` agrees to all of them. `cargo run` builds the `mozaic` command line the first time.

   ```
   cargo run -p mozaicd --bin mozaic -- doctor
   ```

4. Fetch the Claude Code and adapter versions Mozaic's agent uses. They go in `target/agent`.

   ```
   scripts/fetch-agent
   ```

5. Build the daemon, the command line, and the shell holder.

   ```
   cargo build -p mozaicd --bins
   ```

6. Build the extensions. It skips any extension whose inputs haven't changed since its last good build, so after the first time it only rebuilds what you changed.

   ```
   scripts/build-wasm
   ```

7. Start the window. It builds the window's code and opens Mozaic.

   ```
   cd app && bun run start
   ```

   This makes `target/Mozaic.app` (`scripts/app` does that part), so the Dock and ⌘Tab say Mozaic.

The first launch opens a Welcome panel.

## Your first five minutes

Welcome's steps, in the order it gives them. Each has a Show me button.

1. **Run a command.** Type it in a terminal and press Return. It becomes a block with its output, how long it took, and whether it worked. Its ⋮ menu can ask Claude about it.
2. **Type @ to ask Claude.** Start a terminal's line with `@` and say what you'd like. Claude works in that terminal's folder. ⌫ on an empty line goes back to the shell.
3. **⌘P finds anything.** Commands, workspaces, panels, settings, and themes, by a few letters of their name.
4. **Open a scratch** for a quick shell or note. It floats over the canvas; keep it in your workspace or let it go.
5. **Make it yours in Settings.** Themes, layout, shortcuts, what notifies you, and each extension's own settings.

Then open **Extensions**. Terminals, Claude, git, and the apps on the rails are all extensions, and each page says what it adds.

## Change an extension

On an extension's page in Extensions:

- **Customize…** copies its source into `~/.config/mozaic/extensions/<name>/`, a git repo whose first commit is the shipped version. It rebuilds on every save, and Mozaic loads your copy in place of the shipped one.
- **Change it with Claude** is in Send feedback (Help, or ⌘P). It files an issue with what you wrote, makes your copy, and asks Claude to make the change in it.
- **Offer upstream** turns your changes into a pull request on `autumn-air/mozaic`. It needs `gh` signed in.

The commands are `mozaic ext customize`, `mozaic ext diff`, and `mozaic ext offer`. The [extension guide](docs/extensions/README.md) has the rest, including taking in a newer shipped version and undoing your change.

## Make your own

Find out whether an extension already does the job (`mozaic ext list`, or Extensions in the window). If none does, use **New extension** under the list, or:

```
mozaic ext new my-extension
```

It starts from a template, builds it, and writes a guide for you or Claude to work from. The [walkthrough](docs/extensions/walkthrough.md) grows one through a setting, a request, a fact, a fold, and a button in about fifteen minutes.

## License

Mozaic is licensed under the [Apache License 2.0](LICENSE). The extension templates in `templates/` are under [MIT No Attribution](templates/LICENSE) (MIT-0), so an extension you make from one owes nothing to Mozaic and takes whatever license you give it.

## Design history

[Vision](docs/vision.md), [decisions](docs/decisions/README.md), [milestones](docs/milestones.md), the [M3 plan and repo layout](docs/mvp-m3.md), and the [clickable mock](prototypes/mock/index.html). Every script and command is in the [reference](docs/reference.md).
