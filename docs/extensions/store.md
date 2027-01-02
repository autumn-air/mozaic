# Extension store

Mozaic ships its core extensions in this repository. Everything else lives in its author's own repository, and this page lists them so you can find them.

## Install one

Pick an extension below, then ask your agent to add it, or run:

```
mozaic ext add <its GitHub link>
```

Mozaic shows you the repository and commit, whether it has build scripts or proc macros, and how many dependencies it has, and asks before it builds it. Add `--rev <commit or tag>` to pin a commit. Then it shows you the abilities its code was built to use (run programs, read and write files, notify, open panels) what it adds, and the tools your agent can call without asking when Quiet reads is on, and asks before it goes into your extensions. Extensions aren't sandboxed: an extension runs with your rights, and that list isn't enforced. Read the [threat model](../threat-model.md), and add only extensions you trust. The **Store** tab at the top of Extensions lists this page's extensions, and **Add…** on one does the same when its author attached no release; so does **Add from a git URL…** under the list.

If its author attached a release, you can add the files they built instead, with no Rust or `wasm-tools`:

```
mozaic ext add <its GitHub link> --prebuilt
```

Mozaic downloads them from GitHub, checks that they are whole and would load here, and shows the same list before it asks. It can't check that they were built from the repository's code, so you trust the author for that. Add `--rev <tag>` for a release other than the latest. If there is no release, it says so, and the command without `--prebuilt` builds it. In Extensions, **Check it** uses the release when there is one, and **Add it** installs the files you looked at; to build from source instead, use the command. `mozaic ext update <name>` takes in its newest release, after showing what is new in it, and `mozaic ext update <name> --back` returns to the version before.

To change one you added this way, run `mozaic ext fork <name>`. It makes your own copy from the author's source, which builds on your Mac, runs in place of the download, and keeps your settings and data. Updating the download doesn't change your fork; to take in the author's later work, merge it with git, as the fork's `AGENTS.md` says.

## Your own store page

Any Markdown page with an `## Extensions` section of lines like the ones below works as a store. Add its raw address to **Store links** in Extensions' settings, and Store lists its extensions with this page's, saying which page each is from.

## Extensions

No extensions are listed yet. Yours could be the first.

## Get yours listed

1. Put your extension in a public GitHub repository, with a description and a picture or two so people can see what it does (the [extension guide](README.md) says how).
2. Open a pull request that adds one line to the list above, in alphabetical order, its name linked to the repository and what it does in one sentence:

   ```
   - [pr-board](https://github.com/you/pr-board): your open pull requests as a board in a sidebar.
   ```

Your extension's page in Extensions does both for you. Once it builds and passes its tests, **List it in the store…** has your agent check whether an extension that already does the job exists, then get yours ready: a public GitHub repository with a description, a picture in `ABOUT.md`, and every commit pushed. It also builds the files for a release, so people can add yours without git or Rust, and asks you before it publishes them ([Attach a release](#attach-a-release)). It then opens the pull request, and the page says **Store PR made** until it's merged.

![A new extension's page: its steps, and List it in the store…](../images/extensions/store-on-its-way.png)

On the command line, `mozaic ext list-in-store <name> --check` says what yours still needs, and advises attaching a release when your newest one doesn't have both files. You can list it without a release; `mozaic ext list-in-store <name>` opens that pull request for you.

The review is a person reading the pull request. It checks that the extension builds, says what it does, and asks only for what it needs; it isn't a security audit, and a listing isn't a promise the extension is safe.

## Attach a release

Adding an extension from its repository clones and builds it, so whoever adds it needs git, and Rust and `wasm-tools` unless it has nothing to compile. You can also build it for them and attach the files to a GitHub release:

1. Commit your changes, and run `mozaic ext pack` in the extension's folder. It builds the extension, leaves the folders of your Mac out of it, and makes `mozaic-extension.tar.gz` and `mozaic-extension.json`.
2. Push the commit it names.
3. Try the files with the `mozaic ext add <folder> --prebuilt` command it prints. Mozaic won't add them while you have your own copy, so unlink that or move it somewhere else first.
4. Run the `gh release create` command it prints, or attach both files to a release on GitHub yourself. Keep their names, since Mozaic looks for them.

Bump the version in your WIT's `package` line before you pack a change, so each release has a version of its own. Nobody can check that the files were built from the commit they name, so people who install them trust you, as they do when they build your code.
