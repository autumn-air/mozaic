## Recipe: a list and detail app

For browsing items and opening one beside the list, such as pull requests or work items. It's an extension's app, since it changes as you pick.

1. A `filter` with a search `placeholder` and a chip for each kind.
2. A `listing` of the items: each entry's `row` with a `label`, a `detail`, and a `tone`, and an `open` action that picks it.
3. An `empty` when there are none, or the filter leaves none.
4. A `split`, `chosen` while an item is picked: the blocks before it are the list, and the blocks after it the detail beside it. In a narrow panel they take turns.
5. The detail: a `back` to the list, a `headline` for the item, a `facts` card of its fields, then a `section` for each part of it.

```json
[
  { "filter": { "placeholder": "Search pull requests", "chips": [] } },
  { "listing": { "entries": [
    { "row": { "label": "Retry a failed upload once", "detail": "#412 · Ada", "tone": "info" }, "actions": [], "open": { "label": "Open", "request": "pick", "payload": { "id": 412 } } }
  ], "grouping": "as-given" } },
  { "split": { "chosen": true } },
  { "back": { "label": "Pull requests", "request": "pick", "payload": {} } },
  { "headline": { "title": "Retry a failed upload once", "number": "#412" } },
  { "facts": { "title": "Where it stands", "facts": [{ "label": "Checks", "value": "Passed", "tone": "ok" }] } }
]
```

Draw the detail's parts as `section`s, not a `heading` in Markdown, and keep the list's rows to a line each, with the rest in the detail.
