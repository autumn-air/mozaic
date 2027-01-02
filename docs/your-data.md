# Where your data lives, and how to uninstall

Mozaic keeps what it records on your Mac, in these places. Your agent's own conversations with Anthropic are Claude Code's business, and Claude Code keeps its own history in `~/.claude`, which this page doesn't cover.

## Where it is

These are the installed app's places. A Mozaic you run from a checkout may keep its own, [as Mozaic Dev](#a-checkout-and-the-installed-app).

| Place | What's there |
|---|---|
| `~/Library/Application Support/Mozaic/` | Everything Mozaic records. Only you can open it (mode `0700`). |
| `.../log.sqlite` | The log: every fact Mozaic and its extensions record, such as commands that ran, what you and your agent said, panels opened, and settings changed. Mozaic doesn't trim it. |
| `.../content.sqlite` | The content store: what each command printed, text from files you opened, and the larger parts of your agent's work (tool output, tool input, diffs, pictures you attached). It is plain text and pictures, not encrypted. |
| `.../logs/` | One log file per extension, for what it writes to its error output. |
| `.../extensions/` | Each extension's own data, in a folder named for it. |
| `.../pty/` | What keeps your shells running when the window is closed. |
| `.../daemon.lock` | Nothing. The daemon holds it while it runs, so a second one can't start on the same folder. |
| `.../made-by-installed-app` | One word. The installed app writes it when it starts with no log here, so a checkout you run later knows this data is the app's. |
| `.../window/` | The window's own profile: Electron's cookies, storage, and cache, including the session web panels use. |
| `~/Library/Caches/Mozaic/` | Things Mozaic can rebuild: compiled extensions (`folds/`), builds (`build/`, `warm-up/`), the copy `mozaic ext add` builds before it asks (`adding/`), and each extension's cache (`extensions/`). |
| `~/.config/mozaic/` | What you've chosen and made: `settings.toml`, your extensions (`extensions/`), your presets, and the sketches you keep. |

Your terminal output and your agent's work are in the content store, so a command that printed a secret has the secret in the content store until it is cleared.

## A checkout and the installed app

A Mozaic you run from a checkout can have folders of its own, so what you try there stays out of the installed app's data. It is then called Mozaic Dev in the menu bar and the Dock. All your checkouts share that one set. Containers are the exception: both use the same container for a project folder, and its home is in Mozaic's data folder.

| | Mozaic | Mozaic Dev |
|---|---|---|
| Data | `~/Library/Application Support/Mozaic/` | `~/Library/Application Support/Mozaic Dev/` |
| Caches | `~/Library/Caches/Mozaic/` | `~/Library/Caches/Mozaic Dev/` |
| Settings and extensions | `~/.config/mozaic/` | `~/.config/mozaic-dev/` |
| The daemon's output | `~/Library/Logs/Mozaic/mozaicd.log` | `~/Library/Logs/Mozaic Dev/mozaicd.log` |

The installed app always uses Mozaic's. A checkout decides the first time you start it, says what it chose, and saves it as one word in `~/.config/mozaic/checkout-folders`:

- `shared`, when there is already a log in Mozaic's data folder and the installed app didn't make it. So if you ran Mozaic from a checkout before this, you keep your data, settings, and extensions.
- `separate`, otherwise. Your checkouts are Mozaic Dev.

To change it:

1. Quit the checkout's window.
2. Stop its daemon: run `target/debug/mozaic stop` in the checkout. Do this before you change the file. Otherwise that daemon keeps running, with its shells and your agent, and `mozaic stop` then looks for the other one.
3. Write `shared` or `separate` in `~/.config/mozaic/checkout-folders`.
4. Start the checkout again.

Nothing is moved or copied, so each set keeps what it had, and changing the word back brings it back. With `shared`, a checkout and the installed app use one daemon and one log. A newer Mozaic can change the log so that an older one can't open it, so keep the two about as new as each other.

## How long the content store keeps things

Content is cleared by age and size, once an hour, for each kind of content: output of commands, files you opened, and the agent's tool output, tool input, diffs, and pictures are among them. By default it keeps what was opened in the last 30 days and up to 2 GB of each kind, so the whole store can be larger than 2 GB. It goes by when the content was last opened, and the oldest goes first. You change both in `~/.config/mozaic/settings.toml`:

```toml
[retention.block-output]
max-age = "7d"
max-size = "500MB"
```

A kind can have limits of its own. The agent's screenshots are their own kind, `tool-image`, and are kept for 7 days and up to 500 MB, since they are most of the store; its text stays at the limits above. A kind with no limits of its own follows `[retention.block-output]`, so changing that still changes everything else. To change one kind, name it as its package and kind, as `mozaic storage` shows it:

```toml
[retention."mozaic:agent/tool-image"]
max-age = "30d"
max-size = "2GB"
```

An extension gives a kind its first limits with `max-age` and `max-size` in its `[[swept-content]]` table; what you set in `settings.toml` wins. Screenshots stored before this change stay in the agent's tool output and age out with it.

Compiled extensions in the cache are named for the engine that compiled them. When Mozaic starts, it removes the ones for an older engine, since nothing can use them, and says how many and how much in its log. Mozaic compiles the extension again the next time it loads.

`mozaic storage` shows what is kept, by kind, with sizes and what the next sweep will clear, and `mozaic storage clear-caches` moves compiled extensions that are out of date to the Trash. The log has no such limit today. To clear everything, follow the steps for removing your data below.

## Removing an extension

`mozaic ext remove <name>` moves the extension's folder from `~/.config/mozaic/extensions/` to your Trash, and Mozaic stops running it the next time it starts. That is all it does. The facts the extension recorded in the log, its data folder, its cache, its settings, and its content stay.

`mozaic ext remove <name> --forget` also forgets what it can. It lists each thing it will change, with its path, and asks first (`--yes` agrees). Then it moves the extension's data folder (under `~/Library/Application Support/Mozaic/extensions/`), its cache folder (under `~/Library/Caches/Mozaic/extensions/`), and its presets to your Trash, and takes its tables out of `settings.toml`, leaving the rest of the file as it was and putting a copy of the old file in your Trash. The folders are named for the package id with the `:` replaced by `-`, such as `mozaic-git`.

It can't forget two things yet. The facts the extension recorded stay in the log, which only grows. What its commands printed and what its tools returned stay in the content store, which keeps content by what it is and when it was opened, not by which extension made it, so it ages out under the limits above. To clear them now, follow the steps for removing your data below.

## Uninstall Mozaic

Mozaic is built from source, so it has no installer to run backwards. It keeps its files in the places above and in the checkout you built, and it doesn't edit your shell's startup files; its terminals load their own shell integration. If `mozaic doctor` installed tools for you (Rust, wasm-tools), those are yours to keep or remove.

1. Quit the window.
2. Stop the daemon: `mozaic stop`. Shells you left running keep their own processes (`mozaic-pty`); check Activity Monitor for any left and quit them.
3. Move the checkout you cloned to the Trash. It holds the build, including the Electron app.
4. Move `~/Library/Application Support/Mozaic` and `~/Library/Caches/Mozaic` to the Trash. This deletes the log and the content store. If your checkout ran as Mozaic Dev, its folders are the ones named `Mozaic Dev` beside them.
5. Move `~/.config/mozaic` to the Trash if you want to forget your settings, extensions, and sketches, and `~/.config/mozaic-dev` for Mozaic Dev's. Keep them if you might come back.
6. If you used Claude Code through Mozaic and want its history gone, that is in `~/.claude`, and it is Claude Code's, not Mozaic's.
