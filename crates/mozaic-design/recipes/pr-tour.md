## Recipe: a pull request tour

For explaining a branch or a pull request chunk by chunk, to someone reading it for the first time.

1. A `headline`: the title, the number as `number`, the repository as `crumb`, where it stands as `state`, and a `byline` of the author, a few plain words, and the branch as `code`.
2. One `stats` row: files, lines (`+1,088`, with `−7` as its `change`), and commits.
3. One or two sentences of `markdown` saying what the change does and why.
4. A `section` for each chunk of work, its title numbered and under 56 letters, such as `1. Retry a failed upload once`, folding the blocks under it (`folds`), every chunk after the first `closed`.
5. In each chunk: a sentence saying what it does, then an `excerpt` for each file that matters: its `path`, its `first-line`, the `code` cut to the lines that matter, and what they do as `says`.
6. A `banner` inside the chunk it's about: tone `warn` for anything the reader should check, `info` for a note.
7. An `ask` ending each chunk, Ask about this chunk…, that sends the question to the agent.
8. A last `section`, Tests: a `checklist` with a check for each chunk, `ok` when it's covered and `warn` with the gap as its `detail`.

```json
{ "title": "Retry a failed upload once", "blocks": [
  { "headline": { "title": "Retry a failed upload once", "number": "#412", "crumb": "acme/web", "byline": [{ "person": "Ada" }, { "text": "wants to merge into" }, { "code": "main" }] } },
  { "stats": [{ "label": "Files", "value": "6" }, { "label": "Lines", "value": "+214", "change": "−12" }, { "label": "Commits", "value": "3" }] },
  { "markdown": "An upload that fails on a dropped connection is tried once more before the person sees an error." },
  { "section": { "title": "1. Retry a failed upload once", "folds": 2 } },
  { "markdown": "The uploader catches a dropped connection and sends the file again." },
  { "excerpt": { "path": "/repo/src/upload.ts", "first-line": 41, "code": "if (error.dropped && sent === 0) {\n  return upload(file, { retried: true })\n}", "language": "typescript", "says": "It retries only when nothing reached the server." } },
  { "section": { "title": "2. Say when the retry fails too", "folds": 1, "closed": true } },
  { "markdown": "The second failure shows the error the first one would have." }
] }
```

Don't write a chunk's title as a `heading` or a bold line in Markdown, put a button named after a file over its code, or hold sentences in a table's cells.
