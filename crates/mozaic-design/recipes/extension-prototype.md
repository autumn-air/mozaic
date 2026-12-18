## Recipe: an extension prototype

For showing a person the extension you propose in the places it would live, on stand-in data, before you write any code.

1. Set `"kind": "extension-prototype"`, a `title` that names the extension, and an `icon`, a named icon such as `server`, for its rail app. Leave out the top-level `blocks`: each place holds its own.
2. List `places`, one for each place the extension would show up, with the blocks it will really use:
   - `"in": "panel"`: a panel on the canvas, drawn as the extension's panel query would draw it.
   - `"in": "rail"`: an app in the rail, drawn as its section's query would, on the `side` `left` or `right` (`right` when left out). Give it a `title` when the app is named differently from the extension. A rail place may name its own `icon`; list a second `rail` place for a second app.
   - `"in": "inbox"`: a line the extension would raise, with its `title`, a `detail`, and a `severity` of `info`, `warn`, or `bad`.
   - `"in": "selection"`: the right-click actions the extension would add, as `entries` with a `label` and a `detail`; they are offered on anything you right-click, in a Prototype submenu, and only say they are a sample.
   - `"in": "settings"`: the settings the extension would add, as `entries` with a `label`, a `detail`, the `value` shown, and a `kind` (`toggle`, `choice` with its `options`, `number`, or `text`) for the control it is drawn as, switched off; they get a Settings tab named for the prototype, marked Prototype, and are saved nowhere.
   - `"in": "palette"`: the ⌘P commands the extension would add, as `entries`, each with a `label` and a `detail`; they list under Prototype and only say they are a sample when pressed.
3. Use stand-in data: real-looking rows, names, and counts. A button draws but does nothing, so write what it would do in its label.
4. Show it with `sketch_show`. Every place opens together, each named with Prototype, and the panel and the rail app each under a Prototype bar that holds Build it and Drop it.
5. The person comments with threads on the places, as on anything else, and each comment reaches you as they write it. Change the file to revise the prototype and show it again: a place the file no longer lists closes.
6. Build the extension only when Build it arrives. Build it and Drop it each close every place.

```json
{ "kind": "extension-prototype", "title": "Port chips", "icon": "server", "places": [
  { "in": "panel", "blocks": [
    { "section": { "title": "Ports", "count": "2 listening", "folds": 0 } },
    { "listing": { "entries": [
      { "row": { "tone": "ok", "label": "web", "detail": "4201 · terminal 1" } },
      { "row": { "tone": "ok", "label": "api", "detail": "4300 · terminal 2" } }
    ] } }
  ] },
  { "in": "rail", "title": "Ports", "blocks": [
    { "listing": { "entries": [
      { "row": { "tone": "ok", "label": "web", "detail": "4201" } },
      { "row": { "tone": "ok", "label": "api", "detail": "4300" } }
    ] } }
  ] },
  { "in": "inbox", "title": "web stopped listening", "detail": "4201 · terminal 1", "severity": "warn" },
  { "in": "palette", "entries": [{ "label": "Show ports", "detail": "opens the Ports panel" }] },
  { "in": "selection", "entries": [{ "label": "Explain port", "detail": "says what listens on it" }] },
  { "in": "settings", "entries": [{ "label": "Poll every", "detail": "seconds between checks", "value": "5", "kind": "number" }] }
] }
```

A status-bar item and a theme colour can't open as places; draw them inside a panel and say so. Draw them as blocks inside a panel for now and say so in the prototype.
