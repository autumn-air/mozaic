// @vitest-environment jsdom
import { describe, expect, it } from "vitest"
import type { Thread } from "../src/generated/mozaic_threads.ts"
import {
  chipOf,
  countOf,
  entrySubject,
  placeThreads,
  subjectOf,
  subjectStream,
  textMap,
} from "../src/renderer/threads.ts"

const thread = (id: string, quote: string, line: number | null = null, resolved = false): Thread => ({
  id,
  quote,
  line,
  resolved,
  comments: [{ author: "Autumn", agent: false, text: "Why?" }],
  agent: null,
  agentName: null,
  place: null,
  answering: false,
  unread: false,
})

describe("placing threads", () => {
  const text = "fn a() {}\nfn resolve_path() {}\nlet x = resolve_path();\n"

  it("puts a thread on its words", () => {
    const { placed, lost } = placeThreads(text, [thread("t1", "let x")])
    expect(placed.map(({ thread: { id }, from, to }) => [id, from, to])).toEqual([["t1", 31, 36]])
    expect(lost).toEqual([])
  })

  it("picks the occurrence nearest the line it started on", () => {
    const [near] = placeThreads(text, [thread("t1", "resolve_path", 3)]).placed
    expect(near?.from).toBe(text.lastIndexOf("resolve_path"))
    const [first] = placeThreads(text, [thread("t1", "resolve_path", 2)]).placed
    expect(first?.from).toBe(text.indexOf("resolve_path"))
    const [unlined] = placeThreads(text, [thread("t1", "resolve_path")]).placed
    expect(unlined?.from).toBe(text.indexOf("resolve_path"))
  })

  it("follows its words when the text above them changes", () => {
    const edited = `// new\n// lines\n${text}`
    const [moved] = placeThreads(edited, [thread("t1", "let x", 3)]).placed
    expect(moved?.from).toBe(edited.indexOf("let x"))
  })

  it("loses a thread whose words are gone", () => {
    const { placed, lost } = placeThreads(text, [thread("t1", "let y"), thread("t2", "fn a")])
    expect(placed.map(({ thread: { id } }) => id)).toEqual(["t2"])
    expect(lost.map(({ id }) => id)).toEqual(["t1"])
  })

  it("matches words across line breaks and runs of spaces", () => {
    const { placed } = placeThreads("one\n  two   three", [thread("t1", "one two three")])
    expect(placed).toHaveLength(1)
  })

  it("leaves resolved threads out unless asked", () => {
    const threads = [thread("t1", "fn a", null, true)]
    expect(placeThreads(text, threads).placed).toEqual([])
    expect(placeThreads(text, threads).lost).toEqual([])
    expect(placeThreads(text, threads, true).placed).toHaveLength(1)
  })

  it("gives two threads on the same words their own marks", () => {
    const { placed } = placeThreads(text, [thread("t1", "fn a"), thread("t2", "fn a")])
    expect(placed.map(({ thread: { id } }) => id)).toEqual(["t1", "t2"])
  })
})

describe("counting", () => {
  it("counts the open threads on the same words as one mark", () => {
    expect(countOf([thread("a", "x"), thread("b", "x", null, true)])).toBe(1)
  })

  it("counts comments in a thread", () => {
    const talked = { ...thread("a", "x"), comments: [...thread("a", "x").comments, ...thread("a", "x").comments] }
    expect(countOf([talked])).toBe(2)
  })
})

describe("what a thread is kept under", () => {
  it("is a stream named for what it is on", () => {
    expect(subjectStream("mozaic:file|/a.rs")).toBe("thread:mozaic:file|/a.rs")
  })
})

describe("the text of a panel", () => {
  it("joins its text nodes and says which node an offset is in", () => {
    document.body.innerHTML = "<div id=r><p>Hello <b>big</b></p><p>world</p></div>"
    const map = textMap(document.getElementById("r") as HTMLElement)
    expect(map.text).toBe("Hello big\nworld")
    const range = map.range(6, 9)
    expect(range?.toString()).toBe("big")
    expect(map.range(0, 15)?.toString()).toBe("Hello bigworld")
  })
})

describe("the title-bar chip", () => {
  it("says answering while an agent works on an open thread, then answered until it is opened", () => {
    expect(chipOf([thread("t1", "a")])).toBeNull()
    expect(chipOf([{ ...thread("t1", "a"), answering: true }])).toBe("answering")
    expect(chipOf([{ ...thread("t1", "a"), unread: true }])).toBe("answered")
    expect(
      chipOf([
        { ...thread("t1", "a"), unread: true },
        { ...thread("t2", "b"), answering: true },
      ]),
    ).toBe("answering")
  })

  it("ignores a resolved thread", () => {
    expect(chipOf([{ ...thread("t1", "a", null, true), unread: true }])).toBeNull()
  })
})

describe("what a selection's thread is on", () => {
  const selection = { panel: "terminal:1", about: "mozaic:agent", key: null as string | null }

  it("is the turn or command it was made in, not the panel", () => {
    const key = entrySubject("mozaic:agent", "terminal:1", "turn:3")
    expect(key).toBe("mozaic:agent|terminal:1|turn:3")
    expect(subjectOf({ ...selection, key }, "mozaic:terminal|home")).toBe(key)
  })

  it("is what the panel shows otherwise", () => {
    expect(subjectOf({ ...selection, key: "stale" }, "mozaic:file|/a.rs")).toBe("mozaic:file|/a.rs")
    expect(subjectOf(selection, undefined)).toBeNull()
  })
})
