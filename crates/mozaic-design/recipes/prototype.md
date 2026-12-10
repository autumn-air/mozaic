## Recipe: a prototype

For asking the person to pick between designs, one decision at a time.

1. A sentence or two of `markdown` saying what is being decided and why now.
2. For each decision:
   - a `heading` saying the question, short, since it names the step;
   - a sentence on what's at stake;
   - an `options` block with a `state` and 2 to 4 options, each with a `label` that reads alone, what it is as `says`, a few short `pros` and `cons`, and a `picture` of it; name the one you'd pick as `recommended`, and the one built now, if any, as `built`;
   - an option's `blocks`, when its picture isn't enough, showing more of it while it's picked.
3. After the last decision, a `section`, Smaller choices, with a `checklist` of what you'd settle while building: each check's `label` the choice, its `detail` your pick, and its tone `idle`.

```json
{ "title": "Where design notes show", "state": { "where": "both" }, "blocks": [
  { "markdown": "The design check finds what reads badly in a sketch. Where should it say so?" },
  { "heading": "1. Where the notes show" },
  { "markdown": "The agent needs them to fix the sketch; you may want them too." },
  { "options": { "state": "where", "label": "Notes", "recommended": "both", "options": [
    { "value": "both", "label": "Banner and reply", "says": "A quiet banner over the sketch, and the same notes in the agent's answer.", "pros": ["You see what the agent sees"], "cons": ["One more line over the sketch"], "picture": { "path": "mocks/banner.png", "alt": "An info banner listing two notes over the sketch" } },
    { "value": "reply", "label": "Only the reply", "says": "The agent hears the notes; the sketch shows none.", "pros": ["Nothing over the sketch"], "cons": ["You can't tell why it changed"] }
  ] } },
  { "section": { "title": "Smaller choices", "folds": 1 } },
  { "checklist": { "checks": [{ "tone": "idle", "label": "The banner's tone", "detail": "info, under any problems" }] } }
] }
```

Don't put an option's picture above its question, write Send or note buttons of your own, or offer more than 4 options; use a `choice` for 5 or more.
