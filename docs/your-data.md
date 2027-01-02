# Where your data lives, and how to uninstall

Mozaic keeps what it records on your Mac, in these places. Your agent's own conversations with Anthropic are Claude Code's business, and Claude Code keeps its own history in `~/.claude`, which this page doesn't cover.

## Where it is

| Place | What's there |
|---|---|
| `~/Library/Application Support/Mozaic/` | Everything Mozaic records. Only you can open it (mode `0700`). |
| `.../log.sqlite` | The log: every fact Mozaic and its extensions record, such as commands that ran, what you and your agent said, panels opened, and settings changed. Mozaic doesn't trim it. |
| `.../content.sqlite` | The content store: what each command printed, text from files you opened, and the larger parts of your agent's work (tool output, tool input, diffs, pictures you attached). It is plain text and pictures, not encrypted. |
| `.../logs/` | One log file per extension, for what it writes to its error output. |
| `.../extensions/` | Each extension's own data, in a folder named for it. |
| `.../installed/` | Extensions someone else built, each in a folder named for its package. `.records/` in it says where each came from, when you added it, its files, and what you let its tools do. `.previous/` keeps the version before each update, with the same about it, so you can go back. `.staging/` holds one while Mozaic checks it and asks you, and is emptied after. |
| `.../pty/` | What keeps your shells running when the window is closed. |
| `.../daemon.lock` | Nothing. The daemon holds it while it runs, so a second one can't start on the same folder. |
| `.../window/` | The window's own profile: Electron's cookies, storage, and cache, including the session web panels use. |
| `~/Library/Caches/Mozaic/` | Things Mozaic can rebuild: compiled extensions (`folds/`), builds (`build/`, `warm-up/`, `packing/`), the files `mozaic ext pack` makes (`packed/`), the copies `mozaic ext add` and `mozaic ext update` build before they ask (`adding/`, one for each run, removed when it ends), the copy `mozaic ext outdated` reads of an extension that has a newer commit, which it deletes when it's done (`checking/`), and each extension's cache (`extensions/`). |
| `~/.config/mozaic/` | What you've chosen and made: `settings.toml`, your extensions (`extensions/`), your presets, and the sketches you keep. |

Your terminal output and your agent's work are in the content store, so a command that printed a secret has the secret in the content store until it is cleared.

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

`mozaic ext remove <name>` moves the extension's folder from `~/.config/mozaic/extensions/` to your Trash, and Mozaic stops running it the next time it starts; until then a notice says it keeps running, unless another copy of it takes over. That is all it does. An extension someone else built goes the same way from `installed/`, and what Mozaic kept about it there, its record and the version before it, is deleted. The facts the extension recorded in the log, its data folder, its cache, its settings, and its content stay.

`mozaic ext remove <name> --forget` also forgets what it can. It lists each thing it will change, with its path, and asks first (`--yes` agrees). Then it moves the extension's data folder (under `~/Library/Application Support/Mozaic/extensions/`), its cache folder (under `~/Library/Caches/Mozaic/extensions/`), and its presets to your Trash, and takes its tables out of `settings.toml`, leaving the rest of the file as it was and putting a copy of the old file in your Trash. The folders are named for the package id with the `:` replaced by `-`, such as `mozaic-git`. It refuses while you have both a fork and the download it came from, since they share that data: remove one of them first, without `--forget`.

It can't forget two things yet. The facts the extension recorded stay in the log, which only grows. What its commands printed and what its tools returned stay in the content store, which keeps content by what it is and when it was opened, not by which extension made it, so it ages out under the limits above. To clear them now, follow the steps for removing your data below.

## What leaves your Mac when you add one

`mozaic ext add <GitHub link> --prebuilt` downloads two files from GitHub with the `curl` that comes with macOS, and `mozaic ext update` does the same for an extension you added that way. In Extensions, **Check it** and **Add it** do it too, for a GitHub link, and so do **Update…** and **Update** on the page of one you added. GitHub sees your address and which extension you asked for. Mozaic sends no token, no cookie, and nothing about you, and it doesn't read your `.curlrc`. Nothing is downloaded until you run one of them. When there is no release to download, **Check it** clones the repository with your own `git`, as `mozaic ext add <git url>` does, and **Update…** does the same for one you added from source. `mozaic ext fork` clones the extension's repository with your own `git`, so its host sees what it sees of any clone, and building the fork downloads the crates it uses.

`mozaic ext outdated` asks where each extension you added came from whether there is a newer one. For one its author built, it reads the newest release's description from GitHub the same way, and not the extension itself. For one you added from source, it runs your `git` against the repository it came from, and git sends what it always sends there, such as the sign-in it has for a private one. `--local` asks nobody.

Mozaic runs that check by itself once a day, and again when an update to Mozaic turns off an extension you added. If it can't reach anyone, it tries again in an hour. Each extension you add is checked once soon after, too. So GitHub, or the host you added it from, sees your address and which extensions you added. It isn't told which version you have. Nothing is installed: an update that is out shows in Extensions and in the Inbox, and you take it with **Update…** on the extension's page, or `mozaic ext update`. To stop these checks, turn off **Look for updates to extensions you added** in Settings. **Check for updates** in Extensions looks when you press it, whatever the setting says.

## Uninstall Mozaic

Mozaic is built from source, so it has no installer to run backwards. It keeps its files in the places above and in the checkout you built, and it doesn't edit your shell's startup files; its terminals load their own shell integration. If `mozaic doctor` installed tools for you (Apple's command line tools, Rust, wasm-tools), those are yours to keep or remove.

1. Quit the window.
2. Stop the daemon: `mozaic stop`. Shells you left running keep their own processes (`mozaic-pty`); check Activity Monitor for any left and quit them.
3. Move the checkout you cloned to the Trash. It holds the build, including the Electron app.
4. Move `~/Library/Application Support/Mozaic` and `~/Library/Caches/Mozaic` to the Trash. This deletes the log and the content store.
5. Move `~/.config/mozaic` to the Trash if you want to forget your settings, extensions, and sketches. Keep it if you might come back.
6. If you used Claude Code through Mozaic and want its history gone, that is in `~/.claude`, and it is Claude Code's, not Mozaic's.
