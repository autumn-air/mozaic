import { describe, expect, it } from "vitest"
import type { StreamItem } from "../src/generated/mozaic_ui.ts"
import {
  countdownChip,
  fromSource,
  merged,
  type Noun,
  type Row,
  secondsLeft,
  signClass,
  spokenChip,
} from "../src/renderer/stream.ts"

const COMMAND: Noun = { one: "command", many: "commands" }

const entry = (id: string, at: number, tone: "ok" | "bad" = "ok"): StreamItem => ({
  _tag: "entry",
  id,
  startedAt: BigInt(at),
  durationMs: 100n,
  folder: "/repo",
  title: `make ${id}`,
  styledTitle: null,
  sign: null,
  about: [],
  tone,
  chip: tone === "ok" ? "✓" : "exit 1",
  note: null,
  body: [],
  buttons: [],
  menu: [],
  opens: "asLeft",
  stop: null,
  countsTo: null,
})

const divider = (at: number, clears: boolean): StreamItem => ({
  _tag: "divider",
  startedAt: BigInt(at),
  label: clears ? "Cleared" : "Shell restarted",
  clears,
  tone: null,
  hover: null,
})

const other = (key: string, at: number): Row<string> => ({
  _tag: "item",
  item: {
    key,
    at,
    ended: at + 10,
    folder: "/repo",
    failed: false,
    stopped: false,
    flat: false,
    noun: { one: "turn", many: "turns" },
    shown: key,
  },
})

const keys = <T>(rows: readonly Row<T>[]) => rows.map((row) => (row._tag === "item" ? row.item.key : row.divider.label))

describe("a stream", () => {
  it("reads a source's entries and dividers, a failed entry counting as failed", () => {
    const rows = fromSource("mozaic:terminal", COMMAND, [entry("1", 10), divider(20, false), entry("2", 30, "bad")])
    expect(keys(rows)).toEqual(["mozaic:terminal/1", "Shell restarted", "mozaic:terminal/2"])
    const last = rows[2]
    expect(last?._tag === "item" && last.item.failed).toBe(true)
    expect(last?._tag === "item" && last.item.ended).toBe(130)
  })

  it("marks a source's entries flat when it draws as a chat, and not as cards", () => {
    const flat = (layout?: "chat" | "cards") => {
      const [row] = fromSource("t", COMMAND, [entry("1", 10)], layout)
      return row?._tag === "item" && row.item.flat
    }
    expect([flat(), flat("cards"), flat("chat")]).toEqual([false, false, true])
  })

  it("merges sources by when things started, a divider first at the same moment", () => {
    const terminal = fromSource("t", COMMAND, [entry("1", 10), divider(30, false), entry("2", 30)])
    const rows = merged<unknown>([
      { items: terminal, full: false },
      { items: [other("turn", 20)], full: false },
    ])
    expect(keys(rows)).toEqual(["t/1", "turn", "Shell restarted", "t/2"])
  })

  it("starts where the most recent full page does, so no source shows a gap", () => {
    const terminal = fromSource("t", COMMAND, [entry("5", 50), entry("6", 60)])
    const rows = merged<unknown>([
      { items: terminal, full: true },
      { items: [other("old", 10), other("new", 55)], full: false },
    ])
    expect(keys(rows)).toEqual(["t/5", "new", "t/6"])
  })

  it("hides what every source showed before the screen was cleared", () => {
    const terminal = fromSource("t", COMMAND, [entry("1", 10), divider(20, true), entry("2", 30)])
    const rows = merged<unknown>([
      { items: terminal, full: false },
      { items: [other("before", 15), other("after", 25)], full: false },
    ])
    expect(keys(rows)).toEqual(["Cleared", "after", "t/2"])
  })
})

describe("a status chip", () => {
  it("says its tone aloud when it's only a symbol, and nothing more when it has words", () => {
    expect(spokenChip("✓", "ok")).toBe("succeeded")
    expect(spokenChip("✗", "bad")).toBe("failed")
    expect(spokenChip("exit 1", "bad")).toBeNull()
    expect(spokenChip("interrupted", "warn")).toBeNull()
    expect(spokenChip("·", "idle")).toBeNull()
  })
})

describe("a countdown", () => {
  it("reads the seconds left, rounding up, and never below zero", () => {
    expect(secondsLeft(5000, 0)).toBe(5)
    expect(secondsLeft(5000, 1)).toBe(5)
    expect(secondsLeft(5000, 4001)).toBe(1)
    expect(secondsLeft(5000, 9000)).toBe(0)
  })

  it("draws the chip as the seconds left, then says it is sending", () => {
    expect(countdownChip(5000, 0)).toBe("in 5s")
    expect(countdownChip(5000, 3200)).toBe("in 2s")
    expect(countdownChip(5000, 5000)).toBe("sending")
  })
})

describe("an entry's sign", () => {
  it("is the plain pill for the person's @ and the accent pill for any name", () => {
    expect(signClass("@")).toBe("at")
    expect(signClass("Mozaic")).toBe("at named")
  })
})
