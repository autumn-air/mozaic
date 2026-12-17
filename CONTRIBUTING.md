# Contributing to Mozaic

Mozaic is for tinkerers and extension authors, and most of it is extensions, so there is a lot you can change without touching the core. Here is how to help, from least effort to most.

## Three ways to help

1. **Open an issue.** Write up a bug or an idea as an issue on `autumn-air/mozaic` on GitHub, using the issue templates here. Mozaic doesn't file issues for you: the changes it takes are the ones made in a copy and offered back.
2. **Change it in a copy, then make a PR.** On an extension's page in Extensions, **Change it with your agent…** copies it for you to change and asks your agent to make the change there (so do right-click ▸ Agent ▸ **Change it with your agent…**, ⌘P, and the Help menu, for the extension you're in), and **Make a PR…** has your agent review your changes and turn them into a pull request that carries its review, from your fork when you can't push to `autumn-air/mozaic`. It needs `gh` signed in. The [extension guide](docs/extensions/README.md#from-an-idea-to-a-pull-request-or-the-store) shows each step.

   ![Your change: the steps from Copy made to Merged into Mozaic, with Make a PR… under them](docs/images/extensions/change-steps.png)
3. **Work in your own checkout.** Fork the repository, clone your fork, make a branch, and change what you like. When you tell your Claude the branch is ready, it runs the review (below), pushes the branch to your fork, and opens the pull request with the review in its body. Mozaic's **Change it with your agent** can start this for you: with devtools' Core changes set to `checkout`, it makes a branch in your checkout for an extension or the window, and ends by telling Claude how to offer it once you say it's ready.

Change the window, the `mozaic` command line, and extensions freely. The daemon (`crates/mozaicd/src` outside `src/bin/mozaic/`), the host (`crates/mozaic-host/src`), and `wit/reactor.wit` are the contract every extension relies on, so open an issue and talk it through before changing them.

## Build from source

The [README](README.md) takes you from a fresh clone to a running window. If Mozaic is running from the checkout you are changing, work in a worktree so your builds don't reload it: `scripts/worktree new <slug>` makes one with its own build folders, and `scripts/worktree done <slug>` cleans up.

## Checks by tier

Run what your change needs, once, when you think it is done.

| Changed | Run |
|---|---|
| Docs only | nothing beyond the commit hooks |
| Window (`app/`) | `bun run typecheck`, `bun run check`, `bun run test` |
| An extension | the above if the window changed, plus `scripts/build-wasm` and `cargo test -p <name>-extension` |
| `wit/` or a shared crate | the commands in [CLAUDE.md](CLAUDE.md) under "Checks by tier", then the window checks |
| The `mozaic` CLI | `cargo test -p mozaicd --bin mozaic` |

While you work, `scripts/loop <extension>` checks, builds, and tests just what changed, and is much quicker than the full build.

When you push, a hook runs the real tier: every check on everything, which needs built extensions and takes about three minutes. When you open the pull request, CI runs the checks that don't need built extensions. Both have to pass.

## The review every pull request includes

Every pull request carries a review of its latest commit, written by your Claude with the `/review-pr` command in this repository's `.claude/skills/review-pr/`. It reads your branch against `main`, checks it for correctness and for Mozaic's rules (where a feature lives, no code comments, matching the neighboring files, the right checks run, design choices offered as options), fixes what it can, and writes a `## Review` section that starts with `Reviewed: <full commit sha>`. Your Claude does this for you when it opens the pull request.

The review is advisory. CI warns, and does not fail, when the description has no such section or it names an older commit. If you push again, run `/review-pr` again and replace the section; editing the description reruns the check without a new push. At merge, Autumn's own Claude reviews the pull request again and she picks what to do about its open items, so your review helps her but doesn't replace hers.

## What a pull request carries

- What changed and why, how you checked it, and the review. The pull request template has all three.
- The change, with tests where the code has them.

It doesn't carry decision entries: no D numbers, no decision log or release-note lines, no changelog line, and no What's new entry. Autumn adds those when she merges. Where a change has a visible design choice nothing in the repository settles, such as layout, wording, or what shows where, list the options in the description with a recommendation rather than picking one quietly.

Please follow the [code of conduct](CODE_OF_CONDUCT.md). To report a security problem, see [SECURITY.md](SECURITY.md) and don't open an issue.
