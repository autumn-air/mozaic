# Mock browser tests

Headless Playwright scripts that click through the mock and print `NO_ERRORS` when every step passes. Each one also saves a screenshot to the output folder.

Run one:

```sh
PW=~/.claude/skills/pr-score/browser/node_modules/playwright
node tests/search-and-folds.cjs "$PW" "$PWD/index.html" /tmp/mozaic-shots
```

Run all (from `prototypes/mock`):

```sh
PW=~/.claude/skills/pr-score/browser/node_modules/playwright
mkdir -p /tmp/mozaic-shots
for t in tests/*.cjs; do printf '%s ' "$t"; node "$t" "$PW" "$PWD/index.html" /tmp/mozaic-shots | tail -1; done
```

Arguments: the Playwright module path, the absolute path to `index.html`, and a folder for screenshots.
