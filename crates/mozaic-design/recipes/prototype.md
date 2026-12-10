## Recipe: a prototype

For asking the person to pick between designs, one decision at a time.

1. A sentence or two of `markdown` saying what is being decided and why now.
2. For each decision:
   - a `heading` saying the question, short, since it names the step;
   - a sentence on what's at stake;
   - `tabs` with a `state` and 2 to 4 options, each `label` reading alone, such as `A · Cut around the panel`, and the one you'd pick ending with (recommended);
   - each option's `blocks` showing it: an `image` of a mock, or the mock drawn in blocks.
3. After the last decision, a `section`, Smaller choices, with a `checklist` of what you'd settle while building: each check's `label` the choice, its `detail` your pick, and its tone `idle`.

```json
{ "title": "Where design notes show", "state": { "where": "both" }, "blocks": [
  { "markdown": "The design check finds what reads badly in a sketch. Where should it say so?" },
  { "heading": "1. Where the notes show" },
  { "markdown": "The agent needs them to fix the sketch; you may want them too." },
  { "tabs": { "state": "where", "label": "Notes", "options": [
    { "value": "both", "label": "A · Banner and reply (recommended)", "blocks": [{ "image": { "path": "mocks/banner.png", "alt": "An info banner listing two notes over the sketch" } }] },
    { "value": "reply", "label": "B · Only the reply" }
  ] } },
  { "section": { "title": "Smaller choices", "folds": 1 } },
  { "checklist": { "checks": [{ "tone": "idle", "label": "The banner's tone", "detail": "info, under any problems" }] } }
] }
```

Don't put an option's picture above its question, write Send or note buttons of your own, or ask with more than 4 tabs; use a `choice` for 5 or more.
