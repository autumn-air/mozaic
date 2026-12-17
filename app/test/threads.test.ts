// @vitest-environment jsdom
import { EditorState } from "@codemirror/state"
import { describe, expect, it } from "vitest"
import type { Thread } from "../src/generated/mozaic_threads.ts"
import { type ThreadSpot, threadBlocksFor } from "../src/renderer/editor.ts"
import {
  type BlockSpan,
  blockAnchorAt,
  blockOf,
  blockSpans,
  chipOf,
  countOf,
  dropSlots,
  entrySubject,
  type HostBox,
  inHost,
  openCount,
  panelOfSubject,
  placeThreads,
  scaleOf,
  shortPlace,
  slotAfter,
  subjectOf,
  subjectStream,
  textMap,
  threadsOnPanels,
  whereIs,
} from "../src/renderer/threads.ts"

const thread = (id: string, quote: string, line: number | null = null, resolved = false): Thread => ({
  id,
  quote,
  line,
  resolved,
  comments: [{ author: "Sam", agent: false, text: "Why?" }],
  agent: null,
  agentName: null,
  place: null,
  answering: false,
  unread: false,
  anchor: null,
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

  it("prefers a match from where the output starts, and falls back to the title only when the words are not there", () => {
    const entry = "echo plan\nthe plan reads files\n"
    const [inOutput] = placeThreads(entry, [thread("t1", "plan")], false, 10).placed
    expect(inOutput?.from).toBe(entry.indexOf("the plan") + 4)
    const [inTitle] = placeThreads(entry, [thread("t1", "echo")], false, 10).placed
    expect(inTitle?.from).toBe(0)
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

  it("says where the text of an element starts", () => {
    document.body.innerHTML = "<div id=r><p>echo plan</p><div id=o><p>the plan</p></div></div>"
    const map = textMap(document.getElementById("r") as HTMLElement)
    expect(map.startOf(document.getElementById("o") as HTMLElement)).toBe(map.text.indexOf("the plan"))
    expect(map.startOf(document.createElement("i"))).toBeUndefined()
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

describe("a file's thread as a block between the lines", () => {
  const state = EditorState.create({ doc: "fn a() {}\nfn resolve_path() {}\nlet x = 1;\n" })
  const home = { attach: () => undefined, detach: () => undefined }
  const spot = (open: boolean, from: number): ThreadSpot => ({ threads: ["t1"], from, to: from + 4, count: 1, open })
  const blocksAt = (spots: readonly ThreadSpot[]) => {
    const found: { at: number; block: boolean }[] = []
    const cursor = threadBlocksFor(state, spots, home).iter()
    for (; cursor.value; cursor.next()) found.push({ at: cursor.from, block: cursor.value.spec.block === true })
    return found
  }

  it("opens under the line the words are on, at the end of the whole line", () => {
    expect(blocksAt([spot(true, 13)])).toEqual([{ at: state.doc.line(2).to, block: true }])
  })

  it("is there only while the thread is open", () => {
    expect(blocksAt([spot(false, 13)])).toEqual([])
  })

  it("holds one block for each open spot, in line order", () => {
    expect(blocksAt([spot(true, 33), spot(true, 2)]).map(({ at }) => at)).toEqual([
      state.doc.line(1).to,
      state.doc.line(3).to,
    ])
  })
})

describe("placing a count in its panel's own coordinates", () => {
  const panel = (left: number, top: number, width: number, layoutWidth: number): HostBox => ({
    rect: { left, top, width },
    layoutWidth,
    border: { left: 1, top: 1 },
  })

  it("is the same distance from the panel's corner at any zoom, in the panel's own pixels", () => {
    const whole = inHost({ left: 300, top: 250 }, panel(100, 200, 400, 400))
    const half = inHost({ left: 200, top: 225 }, panel(100, 200, 200, 400))
    expect(whole).toEqual({ left: 199, top: 49 })
    expect(half).toEqual({ left: 199, top: 49 })
  })

  it("reads the zoom from how much wider the panel is on screen than in layout", () => {
    expect(scaleOf(panel(0, 0, 300, 600))).toBe(0.5)
    expect(scaleOf(panel(0, 0, 600, 600))).toBe(1)
    expect(scaleOf(panel(0, 0, 0, 0))).toBe(1)
  })

  it("moves with the panel, since only the distance from its corner counts", () => {
    const here = inHost({ left: 360, top: 330 }, panel(100, 200, 400, 400))
    const moved = inHost({ left: 560, top: 380 }, panel(300, 250, 400, 400))
    expect(moved).toEqual(here)
  })

  it("leaves room for a title bar above the words", () => {
    expect(inHost({ left: 10, top: 100 }, panel(0, 0, 400, 400), 30)).toEqual({ left: 9, top: 69 })
  })
})

describe("a thread's slot under its words", () => {
  const page = () => {
    const root = document.createElement("div")
    root.innerHTML = "<p id=one>One words.</p><p id=two>Two words.</p>"
    return root
  }

  it("is a block after the paragraph holding the words, skipped when reading the text", () => {
    const root = page()
    const slot = slotAfter(root.querySelector("#one"), root)
    expect(root.querySelector("#one")?.nextElementSibling).toBe(slot)
    slot.textContent = "a thread said this"
    expect(textMap(root).text).toBe("One words.\nTwo words.")
  })

  it("is found again, not made twice", () => {
    const root = page()
    expect(slotAfter(root.querySelector("#one"), root)).toBe(slotAfter(root.querySelector("#one"), root))
    expect(root.querySelectorAll(".thread-slot")).toHaveLength(1)
  })

  it("goes at the end of the frame when no block holds the words", () => {
    const root = page()
    const slot = slotAfter(null, root)
    expect(root.lastElementChild).toBe(slot)
    expect(slotAfter(null, root)).toBe(slot)
  })

  it("is dropped once nothing is open there", () => {
    const root = page()
    const kept = slotAfter(root.querySelector("#one"), root)
    slotAfter(root.querySelector("#two"), root)
    dropSlots(root, new Set([kept]))
    expect([...root.querySelectorAll(".thread-slot")]).toEqual([kept])
  })

  it("is placed by the block around the end of the words", () => {
    const root = page()
    const words = root.querySelector("#two")?.firstChild as Node
    expect(blockOf(words)?.id).toBe("two")
  })
})

describe("finding threads", () => {
  const listing = (subject: string, id: string, place = "/work/a.rs:4") => ({ subject, thread: id, quote: id, place })
  const held: Record<string, Thread[]> = {
    "mozaic:file|/work/a.rs": [thread("old", "one")],
    "mozaic:agent|terminal:1|turn:3": [thread("mid", "two")],
    "mozaic:web|https://x.test": [thread("new", "three", null, true)],
  }
  const listings = [
    listing("mozaic:agent|terminal:1|turn:3", "mid"),
    listing("mozaic:web|https://x.test", "new", "https://x.test/docs"),
  ]
  const own = new Map([
    ["file:1", "mozaic:file|/work/a.rs"],
    ["web:1", "mozaic:web|https://x.test"],
  ])
  const found = (panels: readonly string[]) => threadsOnPanels(panels, own, listings, (subject) => held[subject] ?? [])

  it("names the panel an entry's subject belongs to, and none for a panel's own", () => {
    expect(panelOfSubject("mozaic:agent|terminal:1|turn:3")).toBe("terminal:1")
    expect(panelOfSubject("mozaic:file|/work/a.rs")).toBeNull()
  })

  it("gathers a panel's own threads and its entries' threads", () => {
    expect(found(["terminal:1"]).map(({ thread }) => thread.id)).toEqual(["mid"])
    expect(found(["file:1"]).map(({ thread }) => thread.id)).toEqual(["old"])
  })

  it("lists a workspace's threads newest first, those never listed last", () => {
    expect(found(["file:1", "terminal:1", "web:1"]).map(({ thread }) => thread.id)).toEqual(["new", "mid", "old"])
  })

  it("lists each thread once when two panels show the same words", () => {
    const twice = threadsOnPanels(
      ["file:1", "file:2"],
      new Map([...own, ["file:2", "mozaic:file|/work/a.rs"]]),
      [],
      () => [thread("old", "one")],
    )
    expect(twice).toHaveLength(1)
  })

  it("counts the open threads", () => {
    expect(openCount(found(["file:1", "web:1"]))).toBe(1)
  })

  it("says where a thread is in a few words", () => {
    expect(shortPlace("/Users/me/work/a.rs:4")).toBe("a.rs:4")
    expect(shortPlace("https://www.x.test/docs")).toBe("x.test/docs")
    expect(whereIs("a.rs", "/work/a.rs:4")).toBe("a.rs:4")
    expect(whereIs("Docs", "https://x.test/docs")).toBe("Docs · x.test/docs")
    expect(whereIs("home", null)).toBe("home")
  })
})

describe("a thread tied to a block", () => {
  const sketch = (...blocks: readonly string[]) => {
    const root = document.createElement("div")
    root.innerHTML = blocks.map((text, at) => `<span data-block="${at}" hidden></span><p>${text}</p>`).join("")
    return root
  }
  const anchored = (quote: string, at: string, text: string): Thread => ({
    ...thread("t", quote),
    anchor: JSON.stringify({ at, text }),
  })
  const placed = (root: Element, ...threads: Thread[]) => {
    const map = textMap(root)
    return { map, ...placeThreads(map.text, threads, false, 0, blockSpans(root, map)) }
  }

  it("reads each block's words, with the marks left out", () => {
    const root = sketch("Two ways", "Option A reads the folder.", "Option B reads the files.")
    const spans: readonly BlockSpan[] = blockSpans(root, textMap(root))
    expect(spans.map(({ at, text }) => [at, text])).toEqual([
      ["0", "Two ways"],
      ["1", "Option A reads the folder."],
      ["2", "Option B reads the files."],
    ])
  })

  it("is written from the block holding the selected words", () => {
    const root = sketch("Two ways", "Option A reads the folder.", "Option B reads the files.")
    const words = root.querySelectorAll("p")[2]?.firstChild as Node
    expect(JSON.parse(blockAnchorAt(root, words) ?? "null")).toEqual({ at: "2", text: "Option B reads the files." })
  })

  it("stays on its words while they are there", () => {
    const root = sketch("Option A reads the files.", "Option B reads the files.")
    const { map, placed: found } = placed(root, anchored("reads the files", "1", "Option B reads the files."))
    expect(map.text.slice(found[0]?.from, found[0]?.to)).toBe("reads the files")
    expect(found[0]?.from).toBeGreaterThan(map.text.indexOf("Option B"))
    expect(found[0]?.changed).toBe(false)
  })

  it("stays on its block when the words change, and says so", () => {
    const root = sketch("Two ways", "Option B starts from the files.")
    const { map, placed: found, lost } = placed(root, anchored("reads the files", "1", "Option B reads the files."))
    expect(lost).toEqual([])
    expect(map.text.slice(found[0]?.from, found[0]?.to)).toBe("Option B starts from the files.")
    expect(found[0]?.changed).toBe(true)
  })

  it("follows its block when blocks are added above it", () => {
    const root = sketch("New", "Two ways", "Option B reads the files.")
    const { map, placed: found } = placed(root, anchored("reads the files", "1", "Option B reads the files."))
    expect(map.text.slice(found[0]?.from, found[0]?.to)).toBe("reads the files")
    expect(found[0]?.changed).toBe(false)
  })

  it("follows its block when blocks are reordered, and tells identical blocks apart by place", () => {
    const root = sketch("Pick", "Same words.", "Same words.")
    const { found } = { found: placed(root, anchored("Same", "2", "Same words.")).placed }
    const second = textMap(root).text.lastIndexOf("Same")
    expect(found[0]?.from).toBe(second)
  })

  it("is lost only when its block is gone", () => {
    const root = sketch("Two ways")
    const { placed: found, lost } = placed(root, anchored("reads the files", "1", "Option B reads the files."))
    expect(found).toEqual([])
    expect(lost.map(({ id }) => id)).toEqual(["t"])
  })

  it("is lost when another block has taken its place", () => {
    const root = sketch("Two ways", "Pick one.")
    const { placed: found, lost } = placed(root, anchored("reads the files", "1", "Option B reads the files."))
    expect(found).toEqual([])
    expect(lost).toHaveLength(1)
  })

  it("is found as before when it was not tied to a block", () => {
    const root = sketch("Option B reads the files.")
    const { placed: found } = placed(root, thread("t", "reads the files"))
    expect(found).toHaveLength(1)
  })
})
