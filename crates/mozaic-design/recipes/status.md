## Recipe: a status panel

For an app that says how something is running, such as a stack's services or a build.

1. A `banner` first, only when something needs the person: tone `bad` or `warn`, a `title` saying what's wrong, the failure's last lines as `output`, and the fix as its `primary`. When all is well, nothing.
2. One `stats` row of the few numbers that matter, such as 5 of 6 up and how long since it deployed.
3. A `section` for each group, with its `count`, holding a `listing` of rows: each `row` with a `tone`, a `label`, a `detail`, and its own `actions`.
4. An `empty` in place of a group with nothing in it, saying what would fill it and offering the button that does.

```json
{ "title": "Stack", "blocks": [
  { "banner": { "tone": "bad", "title": "web stopped", "output": "Error: port 3000 in use", "primary": { "label": "Restart", "request": "mozaic:terminal/run", "payload": { "command": "stack restart web" } } } },
  { "stats": [{ "label": "Up", "value": "5 of 6", "tone": "warn" }, { "label": "Deployed", "value": "12 min ago" }] },
  { "section": { "title": "Services", "count": "6", "folds": 1 } },
  { "listing": { "entries": [
    { "row": { "tone": "ok", "label": "api", "detail": "localhost:5001" }, "actions": [{ "label": "Logs", "request": "mozaic:terminal/run", "payload": { "command": "stack logs api" }, "emphasis": "quiet" }] }
  ] } }
] }
```

Keep one main button for the page: the `primary`, or an `action` that asks `"emphasis": "primary"`. Every other button asks `secondary` or `quiet`, or `danger` when it deletes or stops something, and belongs on its row or under a `menu`.
