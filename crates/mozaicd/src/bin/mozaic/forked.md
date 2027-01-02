# Your fork of {package}

This folder is your own copy of {package}, made from the source of the {version} you had downloaded. Mozaic runs it in place of the download, with the same facts, settings, and data, and trusts it as your own code. The download stays underneath: updating it doesn't change this folder, and it runs again when you remove this one with `mozaic ext remove`.

## The author's later work

The author's repository, {repo}, is the remote `upstream`. You work on the branch `fork`, and the branch `original` is the commit it started from, so `git diff original` shows what has changed since.

To take in what the author did since, commit your changes first, then run `git fetch upstream` and `git merge upstream/HEAD`. To take in one release instead, merge its tag, such as `git merge v1.2.0`. Keep both sides of a conflict, and read what came in: it builds and runs as your own code.

There is no `origin` yet, so a push has nowhere of yours to go. To keep your fork on GitHub, make a repository for it and run `git remote add origin <its address>`.

## Seeing a change

Mozaic rebuilds this folder each time a file changes and loads the new build within a few seconds. Its page in Extensions shows how the last build went, with each compiler problem and a button that opens its file at the line. `mozaic test` here builds it and runs its tests.

## Where things are

- `mozaic.toml`: what the extension adds to Mozaic, such as panels, settings and their defaults, and tools for your agent.
- The WIT file, in `wit/` (a panel without a `Cargo.toml` has `panel.wit` instead, and the build makes `wit/`): what happens in its job (facts), what you can ask it (requests), and what you can read (queries). Everything recorded so far is in these shapes, so change a record only with a version bump and an upcaster: `mozaic ext bump` does both.
- `src/`, when it has code.

Run `mozaic guide {package}` for what it records, does when asked, answers, and adds as it's installed now, and `mozaic guide` for every other extension.
