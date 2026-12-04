import { describe, expect, it } from "vitest"
import { detected } from "../src/renderer/detection.ts"

const RUST =
  "pub fn language(&self) -> Option<&str> {\n    let mut most: Option<(&str, u32)> = None;\n    most.map(|(name, _)| name)\n}"
const SHEBANG = '#!/bin/sh\nset -e\ncd "$(dirname "$0")/.."\n\ntarget=wasm32-unknown-unknown'
const SESSION =
  "$ cargo test -p sketch-extension reader\n    Finished `test` profile in 2.41s\ntest result: ok. 14 passed"
const JSON_TEXT = '{\n  "sketch": 1,\n  "title": "How a right-click reaches an extension",\n  "blocks": []\n}'
const DIFF = "diff --git a/styles.css b/styles.css\n@@ -10,3 +10,2 @@\n-  border: 1px solid;\n+  border: 0;"
const WIT = "record code {\n  text: string,\n  language: option<string>,\n}"
const LISTING = "extensions/sketch/\n  mozaic.toml\n  src/reader.rs\n  src/format.rs\n  tests/show.rs"

describe("detecting the language of a block that names none", () => {
  const cases: [string, string, { path?: string | null; turn?: string | null }, string | null, string | null][] = [
    [
      "Rust after a sentence naming its file",
      RUST,
      { path: "extensions/agent/src/runs.rs", turn: "md" },
      "Rust",
      "path",
    ],
    ["a script with a shebang", SHEBANG, { turn: "rs" }, "sh", "content"],
    ["a terminal session", SESSION, { turn: "rs" }, "console", "content"],
    ["a file that parses as JSON", JSON_TEXT, {}, "json", "content"],
    ["a diff someone pasted", DIFF, { turn: "css" }, "diff", "content"],
    ["WIT in a turn that edited ui.wit", WIT, { turn: "wit" }, "WIT", "turn"],
    ["a folder listing with no hints", LISTING, {}, null, null],
  ]

  it.each(cases)("%s", (_, text, context, fence, cue) => {
    const found = detected(text, context, true)
    expect(found?.fence ?? null).toBe(fence)
    expect(found?.cue ?? null).toBe(cue)
  })

  it("lets the code win over a path, and a path win over the turn's language", () => {
    expect(detected(JSON_TEXT, { path: "a.rs", turn: "ts" }, false)?.fence).toBe("json")
    expect(detected(RUST, { path: "a.rs", turn: "ts" }, false)?.fence).toBe("Rust")
    expect(detected(RUST, { turn: "ts" }, false)?.fence).toBe("TypeScript")
  })

  it("skips a Markdown or text path, and the turn's language when it's Markdown", () => {
    expect(detected(RUST, { path: "README.md", turn: "md" }, false)).toBeNull()
    expect(detected(RUST, { path: "notes.txt" }, false)).toBeNull()
  })

  it("guesses from the code only when asked, and only when sure", () => {
    expect(detected(RUST, {}, false)).toBeNull()
    expect(detected(RUST, {}, true)).toEqual({ fence: "rust", cue: "guess" })
    expect(detected("some words here", {}, true)).toBeNull()
  })
})
