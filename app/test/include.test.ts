import { describe, expect, it } from "vitest"
import { asWords, included, includeStream, queryParts, shownInclude } from "../src/renderer/include.ts"

const NO_FACT = { tone: null, quoted: null, detail: null, was: null, change: null, aside: null }

const answer = (value: unknown) => ({ _tag: "answer", id: 1, answer: JSON.stringify(value) }) as const

describe("an include's query", () => {
  it("is a package and a query name, split at the last slash", () => {
    expect(queryParts("mozaic:git/current-repo")).toEqual({ pkg: "mozaic:git", name: "current-repo" })
    expect(queryParts("current-repo")).toBeNull()
    expect(queryParts("/current-repo")).toBeNull()
    expect(queryParts("mozaic:git/")).toBeNull()
  })
})

describe("the stream an include asks on", () => {
  it("is the panel's own unless it says otherwise", () => {
    expect(includeStream(undefined, "panel:1", null)).toBe("panel:1")
    expect(includeStream({ _tag: "panel" }, "panel:1", "terminal:9")).toBe("panel:1")
  })

  it("is the terminal linked to the panel when it asks beside, and none when there is no terminal", () => {
    expect(includeStream({ _tag: "beside" }, "panel:1", "terminal:9")).toBe("terminal:9")
    expect(includeStream({ _tag: "beside" }, "panel:1", null)).toBeNull()
  })

  it("is a named stream as given", () => {
    expect(includeStream({ _tag: "named", value: "terminal:4" }, "panel:1", null)).toBe("terminal:4")
  })
})

describe("what an include's answer is drawn as", () => {
  it("is the blocks when the query answers blocks", () => {
    const blocks = [{ _tag: "heading", value: "Hello" }]
    expect(shownInclude(answer(blocks))).toEqual({ blocks })
  })

  it("is the blocks inside an ok, and the reason inside an err", () => {
    expect(shownInclude(answer({ _tag: "ok", value: [{ _tag: "caption", value: "x" }] }))).toEqual({
      blocks: [{ _tag: "caption", value: "x" }],
    })
    expect(shownInclude(answer({ _tag: "err", value: "no repo" }))).toEqual({ unanswered: "no repo" })
  })

  it("is a table when the query answers records, with the columns as words in the order they first appear", () => {
    const rows = [
      { name: "main", current: true },
      { name: "topic", current: false, ahead: 2 },
    ]
    expect(shownInclude(answer(rows))).toEqual({
      blocks: [
        {
          _tag: "table",
          columns: ["Name", "Current", "Ahead"],
          rows: [
            ["main", "true", ""],
            ["topic", "false", "2"],
          ],
          cells: null,
          sortable: null,
          sorted: null,
          selectable: null,
        },
      ],
    })
  })

  it("keeps a table's columns in the records' order when the first record leaves some out", () => {
    const rows = [
      { name: "main", current: true },
      { name: "topic", ahead: 2, behind: 1, current: false },
    ]
    expect(shownInclude(answer(rows))).toMatchObject({
      blocks: [
        {
          columns: ["Name", "Ahead", "Behind", "Current"],
          rows: [
            ["main", "", "", "true"],
            ["topic", "2", "1", "false"],
          ],
        },
      ],
    })
  })

  it("puts a column no record places beside a known one after the columns seen before it", () => {
    const rows = [
      { name: "main", ahead: 2 },
      { name: "topic", behind: 1 },
    ]
    expect(shownInclude(answer(rows))).toMatchObject({ blocks: [{ columns: ["Name", "Ahead", "Behind"] }] })
  })

  it("is a card of facts labelled in words when the query answers one record, nested values written as JSON", () => {
    expect(shownInclude(answer({ branch: "main", ahead: 0, files: ["a"], "failed-step": "vitest" }))).toEqual({
      blocks: [
        {
          _tag: "facts",
          title: "",
          rows: null,
          facts: [
            { ...NO_FACT, label: "Branch", value: "main" },
            { ...NO_FACT, label: "Ahead", value: "0" },
            { ...NO_FACT, label: "Files", value: '["a"]' },
            { ...NO_FACT, label: "Failed step", value: "vitest" },
          ],
        },
      ],
    })
  })

  it("is nothing to draw when the query answers nothing or an empty list", () => {
    expect(shownInclude(answer(null))).toEqual({ blocks: [] })
    expect(shownInclude(answer([]))).toEqual({ blocks: [] })
  })

  it("is nothing to draw when every field of what it answers is left out", () => {
    expect(shownInclude(answer({}))).toEqual({ blocks: [] })
    expect(shownInclude(answer([{}, {}]))).toEqual({ blocks: [] })
  })

  it("is the reason when the query failed, or the answer can't be read", () => {
    expect(shownInclude({ _tag: "unanswered", id: 1, reason: "pkg isn't installed", stopped: false })).toEqual({
      unanswered: "pkg isn't installed",
    })
    expect(shownInclude({ _tag: "answer", id: 1, answer: "{nope" })).toEqual({
      unanswered: expect.stringContaining("isn't JSON"),
    })
    expect(shownInclude(answer([{ _tag: "heading" }]))).toEqual({
      unanswered: expect.stringContaining("can't draw"),
    })
  })
})

describe("the include's own words", () => {
  const query = "mozaic:git/current-repo"

  it("turn a field's name into words", () => {
    expect(["branch", "failed-step", "failed_step", "failedStep", "URL", ""].map(asWords)).toEqual([
      "Branch",
      "Failed step",
      "Failed step",
      "Failed step",
      "URL",
      "",
    ])
  })

  it("say a query is loading, and that nothing came back", () => {
    expect(included.loading).toBe("Loading…")
    expect(included.nothing(query)).toBe("mozaic:git/current-repo has nothing to show.")
  })

  it("say why it can't be shown, in full", () => {
    expect(included.failed(query, "mozaic:git isn't installed.\nTry adding it.")).toBe(
      "Can't show mozaic:git/current-repo: mozaic:git isn't installed. Try adding it.",
    )
    expect(included.noTerminal(query)).toBe("Can't show mozaic:git/current-repo: no terminal is beside this panel.")
  })
})
