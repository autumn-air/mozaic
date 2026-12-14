---
name: review-pr
description: Review the current branch against main for correctness and Mozaic's own rules, and write the "## Review" section every pull request carries. Use when the person says a branch is ready, before opening or updating a pull request, or when CI warns that the review is missing or out of date.
---

# Review this branch for a pull request

Every Mozaic pull request includes a review of its latest commit, made by the contributor's Claude with this command. CI only warns when the pull request's description has no `## Review` section naming the head commit, and the maintainer reviews again at merge, but the content is yours to get right. Review the branch as a careful stranger would, and don't soften what you find.

## Steps

1. Work out what is being reviewed. Run `git fetch origin main` if `origin` has it, then use `main` (or `origin/main` when `main` is behind it) as the base. The head is `git rev-parse HEAD`. If the working tree has uncommitted changes, stop and tell the person: the review must name a commit, and what you review must be what is committed. If the branch is not on top of the base, say so and recommend a rebase before reviewing.
2. Read `CLAUDE.md` for the rules, then `git log <base>..HEAD` and `git diff <base>...HEAD`. Read the changed files whole where the diff alone doesn't show the surrounding code, and the neighboring files they should match.
3. Check each of these, and write down what you found:
   - **Correctness.** Logic errors, unhandled cases, bad edge conditions, work that grows with history in a reactor, tests that don't test what they claim.
   - **Where the feature lives.** Features belong in extensions and the window. A change to the daemon (`crates/mozaicd/src` outside `src/bin/mozaic/`), the host (`crates/mozaic-host/src`), or `wit/reactor.wit` needs an issue first: look for the issue and name its number, or flag the change as blocked. The `mozaic` command line under `crates/mozaicd/src/bin/mozaic/` and the window under `app/` are free to change.
   - **No code comments.** Flag every comment the diff adds, except where the surrounding file documents itself consistently and the comment matches that.
   - **Neighboring conventions.** Naming, layout, error handling, test style, and imports match the files beside the change; DRY, small named functions, business logic apart from I/O and presentation.
   - **Additive.** A behavior change sits behind a setting whose default is today's behavior, unless the pull request is fixing a bug. A removed or renamed setting, request, query, fact, or tool, or a changed default, is a finding unless the pull request says why and how people are moved over.
   - **Shared types.** A `wit/` change has regenerated types and goldens, new `mozaic:ui` fields are `option<...>`, a changed record shape has `mozaic ext bump` and upcasters, and `scripts/renderer-purity` passes.
   - **Checks.** The tier in `CLAUDE.md`'s table for what changed was run, once, after the last change. Run what it names yourself when the pull request doesn't show results, or when HEAD has moved since; report each command and whether it passed. If one can't run here, say which and why.
   - **Visible design choices.** Layout, wording, sizes, interactions, and what shows where must be settled by something already in the repo, or the pull request lists each unsettled choice with 2 to 4 options and a recommendation, and built the most conventional one. A silent pick is a finding.
   - **No decision entries.** Contributors add no D numbers, no decision log or release-note lines, no `CHANGELOG.md` line, and no What's new entry. Autumn adds them when she merges. Flag any.
   - **Nothing stray.** No `docs/backlog.md`, no build output, no secrets, no personal paths or names.
4. Fix what you can fix in a small, clearly correct commit, and run the affected check again. A fix changes the head, so finish all fixes before step 5. Leave design questions, and anything that needs the person's decision, in "Left".
5. Get the final head with `git rev-parse HEAD` after the last commit, and write the section.

## What you write

Print the section as Markdown, and when the person has a pull request open, say it is ready to paste into its description under `## Review`, replacing any earlier one. Use exactly this shape; keep each item to a line or two:

```
## Review

Reviewed: <the full 40-character sha of HEAD>

Base: <branch and short sha it was compared with>

### Found
- <finding, with file:line> (fixed in <short sha> | left)

### Checked
- `<command>`: passed | failed | not run (<why>)

### Fixed
- <what changed in the review's own commits, or "nothing">

### Left
- <open item for the author or Autumn, or "nothing">
```

`Reviewed:` carries the full sha on a line of its own, nothing else on it, because the CI warning reads it. If nothing was wrong, say so under "Found" in one line rather than inventing findings.

## After the review

Pushing another commit makes the review out of date; run this command again and replace the section. When the person has said the branch is ready and asked you to open the pull request, push the branch to their fork (never to `autumn-air/mozaic` itself) and open it with `gh pr create --repo autumn-air/mozaic`, using `.github/pull_request_template.md` for the body with this section in it.
