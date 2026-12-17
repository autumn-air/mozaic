// @vitest-environment jsdom
import { EditorState } from "@codemirror/state"
import { beforeAll, describe, expect, it } from "vitest"
import { editor } from "../src/renderer/editor.ts"
import { around, excerptLines, grownLines, inView, type Lines } from "../src/renderer/excerpt.ts"
import { languageNamed, preload } from "../src/renderer/languages.ts"

beforeAll(() => preload(["rust"]))

const body = (count: number, indent = "    ") =>
  Array.from({ length: count }, (_, index) => `${indent}let value${index} = ${index};`)

const rust = (text: string) => {
  const support = languageNamed("rust")?.support
  if (!support) throw new Error("rust did not load")
  return EditorState.create({ doc: text, extensions: [support] })
}

const small = [
  "impl Thing {",
  "    fn open(&self) {",
  ...body(8),
  "    }",
  "",
  "    fn close(&self) {",
  ...body(3),
  "    }",
  "}",
]

describe("the lines an excerpt shows", () => {
  it("takes the function the line is in", () => {
    const state = rust(small.join("\n"))
    expect(excerptLines(state, 6)).toEqual({ first: 2, last: 11 })
  })

  it("takes the enclosing block when the function it is in is short", () => {
    const state = rust(small.join("\n"))
    expect(excerptLines(state, 14)).toEqual({ first: 1, last: 18 })
  })

  it("takes 5 lines either side when the function is longer than 30", () => {
    const long = ["fn big() {", ...body(40), "}"]
    const state = rust(long.join("\n"))
    expect(excerptLines(state, 20)).toEqual({ first: 15, last: 25 })
  })

  it("takes 5 lines either side in a file with no parser", () => {
    const text = Array.from({ length: 40 }, (_, index) => `line ${index + 1}`).join("\n")
    expect(excerptLines(EditorState.create({ doc: text }), 20)).toEqual({ first: 15, last: 25 })
  })

  it("stops at the ends of the file", () => {
    expect(around(2, 40)).toEqual({ first: 1, last: 7 })
    expect(around(39, 40)).toEqual({ first: 34, last: 40 })
  })
})

describe("showing more", () => {
  it("adds 20 lines the way the bar points and stops at the file's end", () => {
    expect(grownLines({ first: 30, last: 40 }, "above", 20, 100)).toEqual({ first: 10, last: 40 })
    expect(grownLines({ first: 10, last: 40 }, "above", 20, 100)).toEqual({ first: 1, last: 40 })
    expect(grownLines({ first: 30, last: 90 }, "below", 20, 100)).toEqual({ first: 30, last: 100 })
  })

  it("shows every line that way with all", () => {
    expect(grownLines({ first: 30, last: 40 }, "above", "all", 100)).toEqual({ first: 1, last: 40 })
    expect(grownLines({ first: 30, last: 40 }, "below", "all", 100)).toEqual({ first: 30, last: 100 })
  })
})

describe("a line in view", () => {
  it("is in view when the panel shows the whole file", () => {
    expect(inView(null, 400)).toBe(true)
  })

  it("is in view between an excerpt's first and last lines, ends included", () => {
    expect(inView({ first: 10, last: 20 }, 10)).toBe(true)
    expect(inView({ first: 10, last: 20 }, 20)).toBe(true)
  })

  it("is out of view above and below an excerpt", () => {
    expect(inView({ first: 10, last: 20 }, 9)).toBe(false)
    expect(inView({ first: 10, last: 20 }, 21)).toBe(false)
  })
})

const notes = (count: number) => Array.from({ length: count }, (_, index) => `note ${index + 1}`)

const tuning = { wrapLines: false, lineNumbers: false, closeBrackets: false, fontSize: 13 }

const excerptAt = (text: string, line: number) => {
  const parent = document.createElement("div")
  document.body.append(parent)
  const shown: { lines: Lines | null } = { lines: null }
  const handlers = {
    changed: () => undefined,
    moved: () => undefined,
    save: () => undefined,
    thread: () => undefined,
    blocks: { attach: () => undefined, detach: () => undefined },
    help: () => null,
    define: () => undefined,
    references: () => undefined,
    shown: (lines: Lines | null) => {
      shown.lines = lines
    },
  }
  const made = editor(parent, text, "long.txt", handlers, tuning)
  made.aim({ line, whole: false })
  return { made, shown }
}

describe("an excerpt when the file's text changes", () => {
  it("keeps its lines when a line outside it changes", () => {
    const { made, shown } = excerptAt(notes(100).join("\n"), 62)
    expect(shown.lines).toEqual({ first: 57, last: 67 })
    const changed = notes(100)
    changed[9] = "note ten"
    made.replace(changed.join("\n"))
    expect(shown.lines).toEqual({ first: 57, last: 67 })
    made.destroy()
  })

  it("moves with its lines when lines are added above it", () => {
    const { made, shown } = excerptAt(notes(100).join("\n"), 62)
    made.replace(["added", "added", "added", ...notes(100)].join("\n"))
    expect(shown.lines).toEqual({ first: 60, last: 70 })
    made.destroy()
  })
})

describe("a whole-file excerpt", () => {
  it("shows every line with no bars", () => {
    const parent = document.createElement("div")
    document.body.append(parent)
    const shown: { lines: Lines | null } = { lines: null }
    const made = editor(
      parent,
      notes(100).join("\n"),
      "long.txt",
      {
        changed: () => undefined,
        moved: () => undefined,
        save: () => undefined,
        thread: () => undefined,
        blocks: { attach: () => undefined, detach: () => undefined },
        help: () => null,
        define: () => undefined,
        references: () => undefined,
        shown: (lines: Lines | null) => {
          shown.lines = lines
        },
      },
      tuning,
    )
    made.aim({ line: 62, whole: true })
    expect(shown.lines).toEqual({ first: 1, last: 100 })
    expect(parent.querySelector(".cm-excerpt-bar")).toBeNull()
    made.destroy()
  })
})
