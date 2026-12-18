import { describe, expect, it } from "vitest"
import type { BarItem } from "../src/generated/mozaic_ui.ts"
import { splitBar } from "../src/renderer/statusItems.ts"

const action = (key: string): BarItem => ({
  key,
  block: {
    _tag: "action",
    label: key,
    request: `mozaic:agent/${key}`,
    payload: "{}",
    strm: null,
    confirm: null,
    emphasis: null,
    icon: null,
    hint: null,
  },
})

const keys = (items: ReadonlyArray<BarItem>) => items.map((item) => item.key)

describe("a session bar's rows", () => {
  it("draws Pause directly before Stop in the status row, and not at the end", () => {
    const bar = splitBar([action("progress"), action("running"), action("pause"), action("stop"), action("claude")])
    expect(keys(bar.status)).toEqual(["progress", "running"])
    expect(keys(bar.actions)).toEqual(["pause", "stop"])
    expect(keys(bar.end)).toEqual(["claude"])
  })

  it("draws Resume alone where Stop would be", () => {
    const bar = splitBar([action("progress"), action("resume"), action("claude")])
    expect(keys(bar.actions)).toEqual(["resume"])
    expect(keys(bar.end)).toEqual(["claude"])
  })

  it("keeps Pause first even when the bar lists Stop first", () => {
    expect(keys(splitBar([action("stop"), action("pause")]).actions)).toEqual(["pause", "stop"])
  })

  it("has nothing in the status row for a bar with only the end items", () => {
    const bar = splitBar([action("claude")])
    expect([bar.status, bar.actions]).toEqual([[], []])
  })
})

describe("the pointer to waiting questions", () => {
  it("sits in the status row with the line, not among the buttons or the end", () => {
    const bar = splitBar([action("progress"), action("waiting"), action("running"), action("stop"), action("claude")])
    expect(keys(bar.status)).toEqual(["progress", "waiting", "running"])
    expect(keys(bar.actions)).toEqual(["stop"])
    expect(keys(bar.end)).toEqual(["claude"])
  })
})
