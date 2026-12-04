import { describe, expect, it } from "vitest"
import type { ActivityItem, ActivityRecord } from "../src/generated/mozaic_window.ts"
import { answerTo, appended, causeOf, matches, payloadOf, summaryOf, titleOf, whoOf } from "../src/renderer/activity.ts"

const record = (fields: Partial<ActivityRecord>): ActivityRecord => ({
  seq: 1n,
  ts: 0n,
  kind: "fact",
  event: "01A",
  strm: "terminal:1",
  source: "mozaic:git",
  typ: "mozaic:git/repo-seen",
  causedBy: null,
  payload: "{}",
  ...fields,
})

const recorded = (fields: Partial<ActivityRecord>): ActivityItem => ({ _tag: "record", ...record(fields) })

const line = (value: string): ActivityItem => ({ _tag: "line", value })

describe("an extension's activity", () => {
  it("keeps the latest, each with a key of its own", () => {
    const kept = appended([], [line("a"), line("b")], 3)
    expect(kept.map(({ key }) => key)).toEqual([1, 2])
    const more = appended(kept, [line("c"), line("d")], 3)
    expect(more.map(({ key }) => key)).toEqual([2, 3, 4])
    expect(more.map(({ item }) => (item._tag === "line" ? item.value : ""))).toEqual(["b", "c", "d"])
  })

  it("names its own types short, others' by their extension, and who asked or was asked", () => {
    const asked = record({ kind: "request", typ: "mozaic:git/status", source: "window" })
    expect(titleOf(asked, "mozaic:git")).toBe("status")
    expect(whoOf(asked, "mozaic:git")).toBe("from window")
    const asking = record({ kind: "request", typ: "mozaic:pty/spawn" })
    expect(titleOf(asking, "mozaic:git")).toBe("pty/spawn")
    expect(whoOf(asking, "mozaic:git")).toBe("to pty")
    const reply = record({ kind: "reply", typ: "mozaic:git/status#reply" })
    expect(titleOf(reply, "mozaic:git")).toBe("status")
    expect(whoOf(reply, "mozaic:git")).toBeUndefined()
  })

  it("sums up a record on one line, an answer by what it says", () => {
    expect(summaryOf(record({ payload: '{"repo": "/me/app",\n "branch": "main"}' }))).toBe(
      '{"repo":"/me/app","branch":"main"}',
    )
    expect(summaryOf(record({ kind: "refused", payload: '{"_tag":"err","value":"no repo here"}' }))).toBe(
      "no repo here",
    )
    expect(summaryOf(record({ kind: "reply", payload: '{"_tag":"ok","value":null}' }))).toBe("")
    expect(summaryOf(record({ payload: JSON.stringify("x".repeat(400)) }))).toHaveLength(160)
    expect(payloadOf(record({ payload: '{"a":1}' }))).toBe('{\n  "a": 1\n}')
  })

  it("filters by kind, type, who, stream, and what it says", () => {
    const refused = recorded({ kind: "refused", payload: '{"_tag":"err","value":"No repo"}' })
    expect(matches(refused, "")).toBe(true)
    expect(matches(refused, "refused")).toBe(true)
    expect(matches(refused, "no REPO")).toBe(true)
    expect(matches(refused, "terminal:1")).toBe(true)
    expect(matches(refused, "agent")).toBe(false)
    expect(matches(line("git: watching /me/app"), "watching")).toBe(true)
  })

  it("finds a request's answer and the request an answer answers", () => {
    const asked = recorded({ kind: "request", event: "01R", typ: "mozaic:git/status" })
    const reply = recorded({ kind: "reply", event: "01S", causedBy: "01R", typ: "mozaic:git/status#reply" })
    const kept = appended([], [asked, reply])
    expect(answerTo(kept, record({ event: "01R" }))?.event).toBe("01S")
    expect(causeOf(kept, record({ causedBy: "01R" }))?.event).toBe("01R")
    expect(causeOf(kept, record({}))).toBeUndefined()
  })
})
