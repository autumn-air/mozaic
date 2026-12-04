# 0021 Extension runtime

Status: accepted · Covers: D53–D57, D83, D86, D89, D90, D94, D98, D106, D113, D139, D144

## Context
ADR 0016 makes backend extensions WASM components and frontend extensions hybrid. This ADR covers packaging, loading, trust, and hot reload.

## Decision
- **D53:** **An extension is a directory with a `mozaic.toml` manifest.**
  ```
  dev.mozaic.git/
  ├── mozaic.toml
  ├── reactor.wasm     does things (capability imports allowed)
  ├── folds.wasm       pure state folds, no imports (ADR 0019)
  ├── frontend.js      optional TS/Effect UI half
  └── wit/git.wit      packages this extension publishes
  ```
  - Folds are a separate component because a component declares one set of imports. `mozaic build` produces both from one crate.
  - An extension that publishes events always ships `folds.wasm`, even with no folds, because its upcasters live there (D47, ADR 0018).
  - The manifest doesn't list capabilities. The daemon reads them from the component's imports.
  - Backend halves can be written in any language that compiles to a WASM component, including TS via componentize-js.
- **D86 (slice 2):** **A reactor is an inbox: everything reaches it as a message, including "that finished".** A reactor never waits. It exports one `handle(message)` call, fuel-limited like a fold, and its imports start work and return at once with an id: spawning a process, writing to it, setting a timer, making a request, emitting an event. When the work produces something or finishes, the daemon delivers another message: `event`, `output`, `exited`, `timer`, `replied`. A request the reactor answers arrives as an `event`, and `handle` returns its answer (ADR 0018, D88); `replied` is for requests a reactor makes, which aren't built yet.
  - **The daemon owns the processes, timers, and connections a reactor starts,** so swapping a reactor (D57) happens between two messages.
    - **Corrected (slice 2, 2026-11-10):** a swap still ends the old instance's processes, because a conversation's in-flight state lives in the instance that started it (the same reason as D94). A running Claude turn is the one thing a reload costs. The conversation itself resumes (D113).
  - **Guests still write normal async code.** A small Mozaic library inside the extension runs its async tasks after each message until they're all waiting again, so `claude.read_line().await` resumes when the next `output` arrives. Claude's ACP SDK runs on top of it.
  - **Messages themselves aren't logged.** A reactor logs what it means, like `agent-turn-started`, by emitting facts. Raw output stays out of the log (ADR 0017).
  - **Probe P9 passed** (2026-11-06; `spike/p9-inbox`): Claude's ACP SDK held a real conversation with `claude-agent-acp` through the inbox, on a 15-line executor that runs tasks after each message until they're all waiting. Two turns, a cancel mid-turn answered in 12 ms, and no messages at all while idle. A `handle` call took 0.5 ms on average, 8 ms at most, and at most 18 million fuel, well under a fold's 100 million.
- **D89 (slice 2):** **Anything that takes time is a Mozaic import shaped for the inbox. Instant things are standard WASI.**
  - **Mozaic imports** start work and return an id, and the result arrives as a message (D86): running a process (`spawn`, `write`, `kill`), timers (`set-timer`), watching a file (`watch` and `unwatch`, with a `changed` message when it changes, through FSEvents; slice 3), and later network requests. `emit`, `reply` (D88), and fold queries round out a reactor's imports.
  - **Standard WASI** covers what finishes at once: files, clocks, and randomness. A Rust extension uses `std::fs` as usual. Files aren't recorded automatically, so an extension that edits them emits its own facts, as the agent does to show Claude's edits as diffs.
  - WASI's network and socket calls wait on pollables, which D86 rules out, so a reactor doesn't get them. Network access comes as Mozaic imports when an extension first needs it.
  - The first set, for the agent in slice 2: `spawn`, `write`, `kill`, `set-timer`, `emit`, `reply`, queries, and WASI files, clocks, and randomness.
- **D90 (slice 2):** **Processes a reactor starts get the environment of a fresh login shell.** Launched from the Dock or Finder, a Mac app gets a bare `PATH` with no Homebrew or nvm, so `node` and the rest of your tools aren't found. When the daemon starts, it runs your login shell once in the background, as VS Code and Zed do, and keeps what it prints after a marker:
  ```sh
  $SHELL -l -i -c 'printf "\0mozaic-env\0"; env -0'
  ```
  - It drops Mozaic's own variables and the shell's per-session ones (`SHLVL`, `PWD`, `OLDPWD`, `_`), and gives the rest to every process a reactor starts, unless `spawn` overrides a variable.
  - Anything your config prints before the marker is ignored. A shell that hasn't answered within 10 s is given up on: reactors get the daemon's own environment, and a problem shows above the prompt (D83).
  - It's held in memory and never logged, since it holds secrets.
  - It doesn't see what you `export` later in a particular terminal. Claude Code's own snapshot of your `.zshrc` still applies inside its Bash tool.
  - Tests run it with a throwaway `HOME`, like every real-shell test.
- **D98 (slice 2):** **A reactor learns its folders from WASI environment variables.**
  - `MOZAIC_EXTENSION` is the extension's own folder, `MOZAIC_EXTENSION_DATA` a folder kept across updates, and `MOZAIC_EXTENSION_CACHE` a folder that Mozaic or macOS may clear. The data and cache folders are named by manifest id under Mozaic's own, so tests that set `MOZAIC_DATA_DIR` stay isolated. The daemon creates them before the reactor starts.
  - They're instant, so they're standard WASI (D89): `std::env::var` in Rust. They're the reactor's own and don't reach the processes it starts.
  - The claude extension keeps adapters and the fallback Claude (D96) in its cache folder and reinstalls whatever is missing.
- **D94 (slice 2):** **A reactor that crashes restarts fresh, up to three times in five minutes.** A trap or running out of fuel ends the instance and everything in its memory. The daemon kills the processes it started, drops its timers, and starts a fresh instance whose first message is `restarted(reason)`. The message that crashed it isn't delivered again.
  - **The fresh instance closes out what was in flight.** It asks its folds what was running and emits facts that end it, like the agent's `turn-ended { reason: "crashed" }`. The guest library's `reactor!` macro needs a `restarted` handler, so no reactor leaves it out by accident.
  - **A third crash within five minutes stops it** until it's installed again, and a problem shows above the prompt (D83). VS Code's extension host uses the same limit.
  - **Extended (Release 1, 2026-11-16):** a reactor also hears `restarted("Mozaic started")` when the daemon first starts it, so it closes out what the last run left in flight and picks its work back up, as the Extension builder does with the extensions it rebuilds.
  - **The restart is a message, not a logged fact.** A reactor logs what it means (D86). A logged `mozaic:reactor/restarted` fact would need a `mozaic:reactor` package with its own folds to upcast it, and every reactor would have to list it in `interface reacts`.
  - What a reactor writes to stderr, a panic message included, goes to the extension's log file with its processes' stderr.
- **D106 (slice 2):** **An extension's settings: the shape in WIT, defaults in `mozaic.toml`, and your values in `settings.toml`.**
  - A package declares `interface settings` holding a record named `settings`, plus the types it uses. The generator types it like any record and refuses shapes TOML can't write plainly (variants, results, tuples, `list<u8>`).
  - The extension's `mozaic.toml` gives every default under `[settings]`, and an extension whose defaults don't fit its WIT doesn't load. You override them under `[extensions."<id>"]` in `settings.toml`, table by table, layered like fold budgets (D83).
  - Both are written in kebab-case, the way the WIT names them (`when-shell-moves = "stay-put"`), and the daemon turns them into the package's WIT JSON. A value that doesn't fit, or settings for an id that isn't installed, shows above the prompt naming the setting as you wrote it, and that extension keeps its defaults.
  - A reactor reads its current settings with the `settings` host import (`mozaic_reactor::settings::<Settings>()`), so a change applies at its next read without restarting it.
  - The agent's `when-shell-moves` (D51) is the first user.
- **D54:** **Sources before M6:** built-ins ship in the app bundle, user extensions go in `~/.config/mozaic/extensions/<id>/`, and `mozaic ext link <path>` loads a dev checkout. Git URLs and a registry wait for M6 (Shareable).
- **D83 (slice 1):** **Your settings live in `~/.config/mozaic/settings.toml`,** beside the extensions folder. You can edit it by hand and keep it in your dotfiles. The settings screen writes the same file, keeping your comments and order, and the daemon reloads it when it changes. If you edit by hand while the app writes, the last write wins.
  - **Settled when built (slice 3, Panel types…):** the window saves one setting at a time with a `save-setting` message to the daemon, naming the package, the setting, and its value. The daemon changes that one value with `toml_edit`, so your comments, order, and inline tables stay. It checks the whole file against the extension's settings before writing and refuses, saying why, when the value doesn't fit or the file doesn't parse. It writes through a link into your dotfiles rather than replacing the link, and reloads at once.
  - **A file that won't parse shows above the prompt** (settled in slice 1), with TOML's excerpt under it and a Dismiss button, while the last good settings stay in force. Fold notices show the same way. This placement is for now: as Mozaic grows toward an IDE, a problems panel is the likely home.
  ```toml
  [terminal]
  keep-prompt-eol-mark = false

  [retention.block-output]
  max-age = "30d"
  max-size = "2GB"

  [folds."dev.mozaic.git"]
  call-fuel = 200_000_000
  ```
- **D55:** **Show imports, grant all.** Installing or updating an extension shows what its components import (`spawn`, `fs`, `net`). Everything is granted, per ADR 0003. A new import on update is highlighted.
- **D56:** **`frontend.js` runs in the main renderer, scoped.** It has no Node access and talks only through the bus. Each extension gets its own Effect scope and error boundary, so a crash shows an error in that contribution only.
- **D57:** **Hot reload.**
  - A changed `reactor.wasm` swaps the instance. In-flight requests get a typed `extension-reloaded` error.
  - A changed `folds.wasm` invalidates its snapshot, so its state is rebuilt from the log.
  - A changed `frontend.js` is re-imported. Its scope is closed and its UI re-renders from bus state.
  - A changed `wit/` package rechecks every importer. A breaking change unloads dependents with a visible error.
  - `mozaic ext link` watches the checkout and reloads on every build.
  - **Settled when built (slice 2, 2026-11-10):**
    - The daemon checks its built-ins folder every second. It reloads once a change has held still for a second, since a build writes several files.
    - A reload loads every extension again, which rechecks every WIT importer. If any of them fails to load, nothing changes, and the window says why. That replaces "a breaking change unloads dependents": while you're building, the last good set is more useful than half of a new one. An extension that disappears needs a restart to unload.
    - Only extensions whose `folds.wasm`, `reactor.wasm`, version, or `mozaic.toml` changed reload. A changed `folds.wasm` rebuilds its state from the log, as before. A reactor swaps: the old instance's processes and timers stop, and its waiting requests fail with "*package* was reloaded". The fresh instance's first message says "it was reloaded". Windows get a `restarted` message, the same as after a crash restart, and every watch is answered again.
    - Not built yet: `frontend.js`, since no extension has one, and `mozaic ext link`.
- **D113 (slice 2):** **A reload resumes each conversation.** A fresh agent instance finds a terminal's session still open in the log and resumes it with ACP's `session/resume` in a new adapter process. This covers a reload, a crash restart, and a daemon restart. It then sets back the session's mode and the options that differ, such as the model. A turn that was running is marked interrupted, and its unfinished tools show as stopped. If the session can't be resumed, for example because nothing was ever sent so Claude kept no transcript, the agent logs why and starts a new one.
- **D139 (slice 3):** **The daemon writes which extensions are loaded into the log.** When the daemon starts, and after each hot reload, it writes `mozaic:catalog/extensions-loaded` on the `mozaic:catalog` stream: each extension's id, package, version, how many facts, requests, and queries it declares, whether it has settings, and the titles of the apps it adds.
  - **`mozaic:catalog` is a built-in extension** that declares the fact, so the daemon writes it through the same checks as any extension's. It folds the latest list and answers `installed()`. Without it, the daemon writes nothing.
  - **Other extensions hear it** with `reacts` and keep what they need as their own fact, since a fold can't fold another package's facts yet. The extension builder does this to list the installed extensions (D137), and asks `installed()` when it restarts.

- **D144 (slice 5):** **A reactor can make requests of other extensions, and attention signals are raised that way.** `request(stream, type, payload)` returns an id at once, as D86 said; the request goes through the same path a window's does, so it's checked against the handler's WIT and logged with the asking extension as its source, and the asker hears `replied` with the answer, or the reason it never reached a handler. Attention (D14) then becomes an extension whose `raise` and `clear` requests any extension can make.
## Consequences
- An extension with state ships two components. The build tool has to hide that.
- A frontend extension can break the shell's DOM. Scoping limits the damage but doesn't prevent it.
- Sharing extensions before M6 means copying directories.

## Options considered
- **D145 (2026-11-12):** **A process a reactor starts can name the terminal it works for,** with the reactor world's `command` gaining `terminal: option<string>`. The daemon's launcher keeps each tagged process under its terminal until it exits, and the terminal's port chips scan those processes and their children along with the shell, so a server Claude starts from a terminal shows a chip there and its Stop works. The agent tags the Claude adapter it starts with its terminal; every other process names none.
  - **Options considered:** each process names its terminal (chosen); the host returns the OS pid and the extension reports it as a fact, which hands sandboxed extensions OS pids and relies on every extension remembering; matching by folder, which guesses when two terminals share one.
  - **Feedback log:** Autumn, on a server Claude started that showed no chip: "[Image #35] i dont see the chip?", then, choosing among the three: "to answer your question: I want a".
- **Manifest:** `mozaic.json` with a JSON Schema, or a field in `package.json`.
- **Sources:** git URLs now, or an OCI/wkg registry now.
- **Trust:** implicit full power with nothing shown, or enforced least privilege with per-capability approval.
- **UI isolation:** an iframe per extension. Hard isolation, but awkward inside blocks and menus.

## Feedback log
- **M1 interview, 2026-11-03.** All four recommendations accepted.
- **Slice 1, 2026-11-06: D83, settings in `~/.config/mozaic/settings.toml`.** No decision had said where settings live. Three options were offered, and Autumn chose the TOML file:
  - **Chosen over settings as events in the log,** which would give history, undo, and live updates through queries, but can't be edited by hand, kept in dotfiles, or easily backed up.
  - **Chosen over a JSON file like VS Code or cmux,** which is familiar and gets editor completion from a schema, but has no comments without JSONC, and differs from `mozaic.toml`.
- **Slice 1, 2026-11-06: problems show above the prompt, for now.** Windows dropped daemon problems that belonged to no request: a settings file that won't parse and fold notices. Three options were offered, and Autumn chose a line above the prompt, noting it should shift as Mozaic tends toward an IDE:
  - **Chosen over a warning chip in the title bar that opens a list,** which is never in the way, but easy to miss and needs a panel.
  - **Chosen over a fading toast,** which is gone if you weren't looking, even while the settings are still broken.
- **Slice 2, 2026-11-06: D86, reactors are inboxes.** No decision had said how a reactor waits. The spike's agent ran one long task that polled every 20 ms. Five options were offered. Autumn asked for more explanation and more options, and whether finished work could just fire more events, which became the inbox:
  - **Chosen over logging every finished thing too,** like Temporal, which would make a reactor's run replayable exactly, but Claude streams hundreds to thousands of updates a turn at about 3 ms per commit, and reactors would have to be fully deterministic.
  - **Chosen over one long-running task waiting on WASI 0.2 pollables,** the earlier recommendation and P2.5's suggestion, which runs async Rust and the ACP SDK unchanged, but a hot reload kills the processes the task owns, a forever-running task can't have a per-call fuel budget, and tests need a scheduler.
  - **Chosen over WASI 0.3 native async,** the standard's direction, which wasmtime 50 calls experimental and not ready for production. The guest library can move onto it later.
  - **Chosen over native-process extensions,** like VS Code's extension host, which is the simplest, but reopens D41 and gives up crash isolation, fuel, and the imports shown at install (D55).
- **Slice 2, 2026-11-06: D89, the shape of a reactor's abilities.** D41 grants full power and D55 shows the imports, but no decision had said what shape each ability takes once reactors never wait. Three options were offered, and Autumn chose Mozaic imports for what takes time and standard WASI for what's instant:
  - **Chosen over Mozaic imports for everything, files included,** which would let the daemon record every file an extension touches, but makes every file read an inbox round trip and needs a whole file API in the guest library.
  - **Chosen over standard WASI for everything,** network and sockets included, the most standard, but WASI's network calls wait on pollables, which would bring back the long-running task D86 chose against.
- **Slice 2, 2026-11-06: D90, the environment for processes a reactor starts.** Started from a terminal, the daemon inherits everything. Started from the Dock it wouldn't find `node`. Three options were offered, and Autumn chose asking the login shell once:
  - **Chosen over each terminal reporting its environment through the zsh integration,** exact for that terminal, but secrets would travel through the terminal's byte stream, only zsh would work, and the agent would wait for the shell's first prompt.
  - **Chosen over the daemon's own environment plus a `node` setting,** the simplest, but launched from the Dock, Claude would start in a bare environment, with paths kept up to date by hand.
- **Slice 2, 2026-11-06: D94, when a reactor crashes.** A crash wipes the reactor's memory, but its processes keep running: about 750 MB per agent session that nobody reads. Four options were offered, and Autumn chose restarting with a limit:
  - **Chosen over stopping it and killing its processes,** the simplest, but one crash takes Claude away from every terminal until `mozaicd` restarts.
  - **Chosen over handing the old processes to the fresh instance,** which could keep a Claude session alive, but the conversation's in-flight state lived in the crashed instance, so the adapter would have to restart anyway.
  - **Chosen over leaving it stopped with its processes running,** which holds their memory until the daemon exits.
  - The option as offered logged a `mozaic:reactor/restarted` fact. It was built as a message instead, for the reasons in D94.
- **Slice 2, 2026-11-09: D98, decided without a question.** The claude extension needs somewhere to install adapters, and a reactor had no environment and didn't know its folders. A `dirs()` host import was proposed first. D89 puts instant things in standard WASI, so environment variables were chosen instead.
- **Slice 2, 2026-11-09: D106, how extensions declare and read settings.** D51's "When the shell moves" needed a setting, and no extension could have one. Three options were offered, and Autumn chose the WIT shape with defaults in `mozaic.toml`:
  - **Chosen over declaring everything in `mozaic.toml`,** with no generator work, but a second schema language beside WIT and untyped strings in the reactor.
  - **Chosen over a daemon-owned `[agent]` section,** the smallest change, but the daemon would learn agent behavior, and the first third-party extension with a setting would force one of the others.
- **Slice 2, 2026-11-10: D113, what a reload does to live work.** A crash restart (D94) lost the conversation: the next `@` started a new Claude session. Three options were offered: end live work, as a crash restart does; resume each conversation; or hold the swap until the agent is idle. Autumn chose resuming:
  > "b. if im in a terminal, why doesn't it just automatically load the claude session from it?"
  - **Chosen over ending live work,** the simplest, but every rebuild of the agent would lose every terminal's conversation.
  - **Chosen over holding the swap until idle,** which never interrupts a turn, but a rebuild during a long turn would take effect later, and a stuck turn would block reloads.
  - The same resume gives M3's restore-only resume after a crash or daemon restart. When a session comes back was asked next (D114, ADR 0020).
- **Slice 3, 2026-11-11: D139, how an extension learns what's installed.** The extension builder was to list the installed extensions (D137), and no extension could see the others. Three options were offered, with the daemon's fact recommended. Autumn said:
  > "a"
  - **Chosen over a host import that asks the daemon,** the smallest change to the log, but only the asking extension sees the answer, and it has to be told to ask again after each reload.
  - **Chosen over the window drawing the list itself,** the quickest, but no extension could use the list, which goes against D138.
  - **Settled when built:** the fact belongs to a new `mozaic:catalog` extension rather than a package the daemon owns, so writing it goes through the same path as any other fact, and the builder hears it with `reacts` because folds can't take another package's facts yet.
- **Slice 5, 2026-11-12: D144, how an extension raises an attention signal.** No extension could write another package's facts or send it a request. Three options were offered: a built-in attention package whose facts any extension may write; each extension listing its current signals through a query, as sidebar apps do (recommended); or first building requests between extensions and giving attention a `raise` request. Autumn said:
  > "c"
  - **Chosen over writing another package's facts,** which keeps every signal in one history, but needs a special permission and makes each extension remember to clear what it raised.
  - **Chosen over signals listed by a query,** which reuses the sidebar-app pattern and clears itself, but has no shared history and leaves dismissals to Mozaic.
  - Requests between extensions are useful well beyond signals, which the recommendation's cost weighed against.
- **Release 1, 2026-11-13: an extension's WIT lives in its folder,** as the D53 layout always showed. Before this, every package but claude's sat in the repo's shared `wit/`, so an extension couldn't be copied or customized on its own (D154). See ADR 0018 for how build scripts find other packages.
- **Release 1, 2026-11-13: `mozaic build` exists,** as D53 named it. `mozaic build [folder] [--into <folder>]` builds one extension's components, by default beside its `mozaic.toml`, so the folder is the D53 layout and loadable as it stands. It carries the `fold` profile itself, so it works outside the repo, and shares the workspace's build cache, so one extension takes seconds. `scripts/build-wasm` now calls it for every extension.
- **Release 1, 2026-11-13: D54's user extensions and `mozaic ext link` are built.** The daemon loads `~/.config/mozaic/extensions/` (`MOZAIC_CONFIG_DIR`) beside the built-ins and watches both for hot reload. An extension there whose package matches a built-in's replaces it (D154), and the built-in comes back when yours is removed.
  - **One of yours that can't load is skipped, not fatal.** It shows as a problem ("isn't built yet: run mozaic build …", or why it failed), and the rest load. On a reload, one of yours that worked before keeps running its last good build until the new one loads. A built-in that fails still stops the load, as before.
  - `mozaic ext link <folder>` builds the folder in place and links it into that folder; `mozaic ext unlink <name>` removes only a link. Two of yours holding the same package is a problem, and only the first loads.
  - A neighbor package whose WIT doesn't parse no longer stops other packages from loading; only the packages that use it fail.
  - Still to come: problems at startup reach only `mozaicd`'s log, as before, until a window connects.
- **Release 1, 2026-11-16: D168, your extensions folder is a Cargo workspace Mozaic writes.** An extension outside the repo needs Mozaic's crates, and a copied built-in's `Cargo.toml` names them as `.workspace = true`. Three options were offered: Mozaic keeps a workspace in your extensions folder whose dependencies point at its own crates by path (recommended), git dependencies on the repo at the release tag, or `mozaic build` patching in local paths. Autumn said:
  > "a"
  - `~/.config/mozaic/extensions/Cargo.toml` mirrors the repo's `[workspace.package]`, `[workspace.dependencies]` (Mozaic's crates by absolute path into its source, `MOZAIC_SDK`), and `fold` profile, with each real extension folder there as a member. Linked folders aren't members; they build in their own workspace.
  - `.cargo/config.toml` beside it puts the build output in Mozaic's cache folder, not your config folder, and tells build scripts where Mozaic's source and your extensions are, so a copied `build.rs` finds the WIT it uses.
  - Mozaic rewrites both when it starts and before `mozaic build` builds one of yours, so they follow the installed Mozaic. A `Cargo.lock` is seeded from Mozaic's own the first time, so your builds use the same crate versions.
  - **Chosen over git dependencies,** which build anywhere with plain Cargo, but need network and GitHub credentials for the private repo, a rewritten `Cargo.toml` for every copied built-in, and a separate compile of Mozaic's crates per extension.
  - **Chosen over patching paths at build time,** which works anywhere offline, but plain `cargo` and rust-analyzer can't see the patch.
- **Release 1, 2026-11-16: the catalog carries the full picture and owns the Extensions app.** `mozaic:catalog` 0.2.0's record names each extension's facts, requests, and queries with their WIT doc comments, the other extensions' facts it hears, where it comes from (shipped, yours, or linked, and whether yours takes a shipped one's place), its folder, whether it has a reactor, and its sidebar apps, scratch kinds, and tools. Its description is the doc comment on its WIT package, which every extension now has. 0.1.0's counts upcast to empty lists, since the daemon notes the list again at every start.
  - The catalog gained a reactor for one request, `show`, which notes which extension's page the Extensions app shows (`shown`); its `section` query draws the list or that page from `mozaic:ui` blocks. Page rendering lives in its own module, apart from the fold.
