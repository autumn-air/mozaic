# Threat model

This page says what Mozaic protects you from today and what it doesn't. It describes what is true now.

## Extensions are reviewed, not sandboxed

An extension runs with your rights. Every extension's reactor can read and write every file you can (the host gives it `/` read and write, in `crates/mozaic-host/src/reactors.rs`), and it can run any program (`spawn`, which the host doesn't check). Mozaic doesn't confine it to the abilities it lists.

"Reviewed" means two things today:

- **The install review.** `mozaic ext add` and `mozaic ext update` show a list of abilities (run programs, read and write your files, use the network, watch files, notify, open panels, change its own settings) before asking. The list is found by scanning the imports of the extension's compiled wasm (`crates/mozaicd/src/bin/mozaic/review.rs`). It is a description of what the extension was built to call. Nothing enforces it, and an extension that lists fewer abilities isn't stopped from doing more.
- **The store review.** A pull request that lists an extension in the [store](extensions/store.md) is read by a person, who checks that it builds, says what it does, and asks only for what it needs.

Add an extension only from someone you trust, and read its code the way you would read a script you were about to run. The extensions Mozaic ships are in this repository and are reviewed with it.

Some things to know before you add one:

- `mozaic ext add <git url>` asks before it builds. It shows the repository, the commit, whether it has a `build.rs` or a proc-macro crate, and how many dependencies it has, and builds only when you say yes. Building still runs the extension's build scripts, macros, and its dependencies' build code with your rights, so read the repository first. Extensions' Add page builds and adds only the commit it showed you, and asks you to check again when the repository has a newer one. **Update…** on an extension's page asks the same two questions, and its build and its update take only the commit it showed.
- Add and update take the newest commit of the repository's default branch unless you pass `--rev <commit or tag>`. Both print the commit and record it in the extension's git config (`mozaic.commit`). A plain update of a pinned extension keeps its pin; only `--rev` moves it. Update shows the old and new commit and the files that changed, and offers the whole code diff beside the ability changes.
- What goes in is the commit you were shown. Each add or update works in a clone of its own, and an update puts in the files it built for the review. With `--expect <commit>`, a later run refuses any other commit before it builds, so a repository that changed since you looked at it isn't built. The command Mozaic prints for you to run next has it. An update is also checked to load in this Mozaic before its review, so a version that can't load never replaces one that runs. None of this says what the code does, or that its dependencies are the ones the last build used.
- `mozaic ext add <GitHub link> --prebuilt` installs files the author built, so none of their code runs until you say yes and Mozaic loads it. Mozaic checks that the files are the ones the release describes, hold only what an extension may (no links, no hidden files, nothing compiled for your Mac already), and would load in this Mozaic. It doesn't check that they were built from the commit they name, or what they do. The SHA-256 comes from the same release, so it shows that the files arrived whole, and with `--expect` that they are the ones you looked at, not who made them. Reading the repository tells you nothing certain about these files: to run only code you can read, leave out `--prebuilt` and build it. Extensions' Add page takes the release when there is one, and its review starts by saying that the author built the files; it builds from source only when there is no release, never because one was refused.
- An extension added either way counts as someone else's: its tools ask, its text counts as untrusted, and it can't confirm its own tools. What you confirmed for a prebuilt one is kept outside its folder.
- `mozaic ext update` takes a prebuilt extension only from the repository or folder it came from, and refuses a release that holds another package or names another repository. It shows what is new before it asks, installs nothing older unless you name it, and keeps the version before, for `--back`. **Update** in Extensions installs only the files whose review it showed. A yes you gave to a read tool lasts while the tool's definition is the same. A definition says what a tool is called, takes, and is described as, not what its code does, so a new version can do something else under the same one.
- `mozaic ext fork` turns a prebuilt extension into your own code. It asks first and says so: it builds the author's source on your Mac, which runs its build scripts, and from then on its tools aren't held back when they change and its text counts as yours. Your agent can run the command too, as it can `mozaic ext link`, so your agent's own rules for running commands are the guard. Read what you merge from the author later, since nothing reviews it for you.
- A tool an extension marks `reads = true` can be called by your agent without asking when your agent's **Quiet reads** setting is on. It is off by default. The install review names those tools as read-only, and for an extension you added, your agent asks about them until you confirm them when `mozaic ext add` asks (or with `mozaic ext reads <name> on`).

## What your agent's scripts can reach

`mozaic_run_script` runs a script your agent wrote, so treat it as written under the influence of whatever your agent has read. Inside, it can call Mozaic's reading tools, the same ones your agent could call one at a time, and write down changes for you to approve (below). It can't call a tool that sends something out, deletes or destroys, has no `[[risk]]`, or comes from an extension you added, nor read with a tool of an added extension you haven't confirmed. The script engine gets no folders, no network, and no environment variables, and runs under limits of time, memory, calls, and result size (`crates/mozaicd/src/bin/mozaic/mcp/script/`).

An extension can add an engine for another language (`[[script-engine]]`). It gets the same sandbox and limits, asks for tools through the same one call, and everything below is enforced outside it: which tools it can reach, your permission rules, what is recorded as read, and the card for changes. What Mozaic can't enforce is that an engine does what the script says. The card shows the script your agent wrote, and another engine may read other things than it says, or write down other changes, or return text of its own to your agent. So the card for changes names the engine's extension, lists every change as it will be made, and you should read the list, not the script. Your agent's own prompt before it runs the script shows the language but not the extension.

An engine from an extension you added is code from outside. It isn't used until you confirm it at a terminal, and again when its file, language, or description changes. A session that runs one counts as having read untrusted text, so in Auto and Never ask its changes are still asked about, and so is sending out once the session has also read something private. Its description reaches your agent once confirmed. Your own extensions' engines are taken at their word, as their tools are. What is left to an added engine: it can call any reading tool a script can, so it can read your private data in place of what the script asked for, and put it in the result your agent reads or in a change you are asked about. It can't send it anywhere itself. As with tools, your agent's shell can change what is confirmed, and can write to Mozaic's cache of compiled engines.

A script refuses a tool that one of your permission rules denies or asks about, by the tool's name, by its server, or by a pattern, and a rule that names an argument refuses the whole tool. It reads only the `deny` and `ask` lists of the managed, user, project, and local `settings.json` files; if one of those files can't be read as settings, a script calls no tool at all. It doesn't see rules you add for one session only, rules passed on a command line, rules from a device profile or your organization's server, or the files of a folder you move your agent to with `/cd`.

A script can also make changes, but only ones whose `[[risk]]` is `changes`, such as moving a card or renaming a panel. While it runs, each is only written down, and if the script fails the list is dropped. When it ends, Mozaic shows the whole list, every tool with every argument in full, and asks once: Make them, or Don't, with no Always allow. The Inbox line for it offers Don't and opening the list, never yes, so you say yes only where every change is in front of you. What runs is exactly what was listed, each tool's definition is checked again just before it runs, the list runs at most once, and it stops at the first failure. Invisible characters are written out, and every value is shown as a value, so what your agent wrote can't pass for Mozaic's words or hide part of the list.

Auto mode (Settings → Your agent), the same setting as for buttons, decides whether it asks: **Auto** and **Never ask** make a script's changes without asking, unless the script or the session before it read text someone else wrote, and then a card says what was changed. Then it always asks, and says what was read. It also asks in plan mode. Only a session Mozaic started can change anything from a script. Your agent can't answer the card with its tools, a script, or a sketch button, and can't change the setting.

What this doesn't cover:

- **In Auto and Never ask, a script's changes skip your agent's own permission mode.** The same tool called on its own would follow it.
- **What counts as read is what Mozaic can see** (below). A file you read counts as private, not untrusted.
- **A change is judged by its label,** which your own extensions are taken at their word for, not by what its code goes on to do, such as the git hooks a branch switch runs.
- **Your agent's shell can answer the card** in a mode that skips asking, as for any of Mozaic's asks.
- **A cancelled or crashed call part way** can leave the first changes made. A cancelled one stops before the next.

Two more things it doesn't change. Your agent's approval of the script covers every other read the script makes, and with Quiet reads on, scripts run without asking, as the single reading tools do, though a list of changes is still asked about as above. And the sandbox holds the script, not your agent: your agent's own shell still runs as you and can still reach Mozaic's socket.

## Saved scripts

Your agent can offer to save a script as a tool (`mozaic_save_script`), which any of your agents can then call by name. It only asks: a card shows the name, what it does, the tools it uses, and the script, and it is saved only when you say yes there, in every permission mode and Auto mode setting. The Inbox line offers opening the script and Don't, never yes. Your agent can't answer the card with its tools, a script, or a sketch button.

What you approve is kept whole in the agent extension's log, and that is what runs: there is no script file to edit. Your agent reads one by name with `agent_read_saved_script`, which only reads it. The answer counts as private and as text others wrote, since the session that wrote the script may have read such text. Offering the same name again asks you again and shows what differs, and the saved one keeps running until you say yes. A saved script can call only the tools it listed, and each call meets your permission rules and the tool's risk as they are when it runs, not as they were when you saved it, so its changes are still collected and asked about as any script's are. A `deny` or `ask` rule on `mozaic_run_script` stops saved scripts too. A saved name can't be a tool's that exists; if an extension adds one later, the extension's tool answers and the Inbox says so. Remove one on its page under Saved scripts in Extensions.

As with every card Mozaic asks about, a program your agent runs in a shell can speak to Mozaic's socket directly, so this guards your agent's tools, not a shell you let it use.

## What reaches your agent from outside

Your agent reads text that other people and programs wrote. Any of it can contain instructions written to look like yours, and a model can follow them. This is prompt injection, and Mozaic can't rule it out. Treat these as untrusted:

- **Tool descriptions.** Every extension's tools reach your agent with the doc comment its author wrote. An extension you add can say anything there.
- **Store pages.** When you ask your agent to add an extension from a store page, it reads that page.
- **Web pages.** Text you select in a web panel and send to your agent goes in with the page's title and address, and your agent can ask what a web panel's title and address are.
- **Terminal output.** A command's output reaches your agent when you send it, and your agent can read recent commands and their output with its tools. Output comes from every program you run and every file you print.
- **Sketches.** Your agent reads sketches and their text, including ones other people made.
- **Files, issues, pull requests, and anything else a tool fetches.** Whatever your agent reads is in this list.

Mozaic doesn't promise to filter or mark any of this before your agent sees it. Your agent's own approval prompts are the guard: before it runs a command or changes a file, it asks unless you've turned a mode on that doesn't. Read what it asks before you approve, and be most careful with the modes that skip asking.

Anything that runs as you on your Mac can also talk to Mozaic's socket and drive its terminals and agents. That is normal for local tools; the socket is yours alone (below).

## Before your agent sends something out

A session that has read text others wrote and also something private asks you before a Mozaic tool sends anything out: typing into a terminal, opening a web address, prompting another agent, running a command, changing a setting, and the rest of the requests marked `sends-out`. It asks even with Quiet reads on and in modes that skip asking. It shows what would be sent and what was read, offers no Always allow, and sends exactly what it showed. If the record of what the session read can't be checked, it asks or refuses.

What counts: each shipped tool's `untrusted` and `private` labels, and your agent's own tools. A file read is private, a web fetch or search is untrusted, and a shell command, a workflow, another MCP server's tool, or a tool Mozaic doesn't know counts as both. A message another agent sends counts as untrusted. Every tool of an extension you added with `mozaic ext add` counts as both and as sending out, whatever it says about itself. Your own extensions are taken at their word.

What this doesn't cover:

- **Your agent's own shell, web fetch, and other MCP servers** send things out without asking Mozaic. A command can reach the network by itself.
- **Text that arrives without a tool call** isn't counted: `CLAUDE.md` and memory files, files you @-mention or attach, excerpts you send, and shell that hooks or skills run.
- **A file you read counts as private, not untrusted**, so a downloaded file or a cloned repository with instructions in it doesn't count until something else does.
- **In a mode that skips asking, your agent's shell can also answer the ask**, through Mozaic's socket. Mozaic's tools and sketches can't, but anything running as you can.
- **A command picked from ⌘P** shows its name and text, not everything it goes on to run.

An added extension's tools are pinned: when a tool's description, arguments, labels, or risk change, your agent doesn't see that tool until you confirm it with `mozaic ext tools <name>`. It doesn't cover what the extension's code does behind an unchanged definition, extensions added before this, or linked folders, and your agent's shell can change the pin.

## Buttons in your agent's panels

A button in a sketch your agent drew can run something on your Mac, and your agent wrote both the button and its label. Auto mode (Settings → Your agent) decides at each press whether it runs or asks: Always ask, Auto (the default), or Never ask. Your agent can't change it with its tools or the `mozaic` command line.

Sending something out and destroying something ask under every setting. So does any change once your agent had read text someone else wrote, or when Mozaic didn't see which session wrote that version of the sketch. Auto also asks before a change that is wide or hard to put back.

Opening a web address, from a button, a link, or a web page block, asks only once your agent had read text someone else wrote, or when Mozaic didn't see who wrote that version, since an address can carry data out. A web page block waits behind a button then. **Always allow this button** isn't offered, or kept, for one that destroys something or that Mozaic can't tell about, and an allowed button that turns out to destroy asks again. Each question is answered once: the card under the button and its line in the Inbox share it.

What a button does is found in this order: the few that never ask (showing a file, the sketch's own, and prompting your own agent); the request's `[[risk]]`, or `reads` on its tool; for a terminal command, a short list of commands that only read; and then Haiku, asked once for each new or changed button. Haiku runs as `claude -p` with no tools, no settings, and no memory, sees only the request and its payload, and can only answer with one of six words. When it can't answer, Mozaic asks and says why.

What this doesn't cover:

- **Haiku can be wrong.** A button's text is written by your agent and may be written to fool it. A wrong `safe` or `changes` runs.
- **A command is judged, not what it runs.** A command that reads only can still run your shell's aliases, or a repository's git settings.
- **A link once opened.** What a web page then loads, links to, or redirects to is the page's, and a page block drawn before your agent read anything stays loaded.
- **A sketch drawn inside another panel,** such as one a card opens, is drawn as your own: its buttons and links don't ask.
- **Your agent's own shell can do anything you can**, including editing Mozaic's settings file, its records, or a sketch. In a mode that skips asking, nothing stops it.
- **Another of your agents editing a sketch** is counted as the session in the terminal that made it.
- **Extensions your agent made** are taken at their word, and their own panels don't ask at all.
- **Sketches that came with a project** always ask, and your own kept sketches never do, as before.

## What is done right

- Mozaic's socket (`mozaicd.sock`) is mode `0600` and its data folder `0700`, so only your user can open them (`crates/mozaicd/src/server.rs`).
- Links leave the window only when they are `http` or `https`, and open in your browser (`app/src/main/links.ts`).
- Web pages in panels run in Electron webviews with no preload, no Node, context isolation, and the sandbox on (`app/src/main/main.ts`), in their own session. A page that asks for a permission is refused unless it is fullscreen or copying; camera, microphone, location, and notifications never reach you. Webviews can't set `allowpopups` or `webpreferences`.
- The main window and its capture window set the sandbox, context isolation, and no Node explicitly, and the window's content security policy also blocks plugins (`object-src`), a changed base address (`base-uri`), and form posts (`form-action`).
- The window draws what extensions say as its own blocks and doesn't use `dangerouslySetInnerHTML`.
- The terminal emulator reads only the few escape codes Mozaic uses. It doesn't act on the clipboard-write code (OSC 52).
- Quiet reads, which lets your agent call read-only tools without asking, is off by default.
- Tune-ups checks a web address before it fetches, and refuses one that answers from a private address (`extensions/tune/src/urlguard.rs`).
- Pull request checks run on `pull_request` with read-only permissions and no secrets.

## Not yet checked

The Rust and JavaScript dependencies haven't been audited with `cargo audit` or `bun audit`. What the `mozaic-act` tools can change without a prompt when your agent is allowed to edit files hasn't been checked.

To report a problem, see [SECURITY.md](../SECURITY.md).
