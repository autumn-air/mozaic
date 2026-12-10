## Recipe: a review

For findings on a change, one at a time, each to post, leave, or ask about. A review is a prototype: each finding is a question, and the person's picks come back to you as a prompt.

1. A sentence of `markdown` saying what was reviewed and how many findings there are.
2. For each finding, most important first:
   - a `heading` naming it in a few words, which also names its step;
   - a sentence on why it matters;
   - a `card` with the file's `path`, `holds: 1`, and an Open button in its `actions`, holding the `code` it's about, with its `language`;
   - `tabs` with a `state` and the choices for it, such as Post as a comment (recommended), Leave it, and Ask about it, each option's `blocks` showing what it would do, such as the comment as `markdown`.
3. Nothing after the last finding: Mozaic ends the review with Send my picks.

```json
{ "title": "Review of #412", "blocks": [
  { "markdown": "Two findings on the upload retry, most important first." },
  { "heading": "1. A retry can send the file twice" },
  { "markdown": "The retry doesn't ask whether the server already has the file, so a drop after the last byte sends it again." },
  { "card": { "path": "src/upload.ts", "holds": 1, "actions": [{ "label": "Open", "request": "mozaic:file/open-at", "payload": { "path": "/repo/src/upload.ts", "line": 41 } }] } },
  { "code": { "text": "if (error.dropped) {\n  return upload(file, { retried: true })\n}", "language": "typescript" } },
  { "tabs": { "state": "first", "label": "Twice", "options": [
    { "value": "post", "label": "Post as a comment (recommended)", "blocks": [{ "markdown": "Should this ask the server whether the file arrived before sending it again?" }] },
    { "value": "leave", "label": "Leave it" },
    { "value": "ask", "label": "Ask about it" }
  ] } }
] }
```

Don't write Send or note buttons of your own, or give a finding more than 4 choices.
