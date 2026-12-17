import { describe, expect, it } from "vitest"
import { away, type Chapter, chaptered, summaryOf, titleOf } from "../src/renderer/chapters.ts"
import type { Noun, Row } from "../src/renderer/stream.ts"

const MINUTE = 60_000
const HOME = "/Users/a"
const COMMAND: Noun = { one: "command", many: "commands" }
const TURN: Noun = { one: "Claude turn", many: "Claude turns" }

const item = (
  key: number,
  folder: string,
  at: number,
  noun: Noun,
  failed = false,
  stopped = false,
  flat = false,
): Row<null> => ({
  _tag: "item",
  item: { key: String(key), at, ended: at + 1000, folder, failed, stopped, flat, noun, shown: null },
})

const block = (key: number, folder: string, at: number, failed = false, stopped = false) =>
  item(key, folder, at, COMMAND, failed, stopped)

const turn = (key: number, folder: string, at: number) => item(key, folder, at, TURN)

const shape = (groups: ReturnType<typeof chaptered<null>>) =>
  groups.map((group) =>
    group._tag === "divider"
      ? "divider"
      : group._tag === "item"
        ? `flat ${group.item.key}`
        : [titleOf(group), group.items.map((each) => Number(each.key)), group.gap === null ? null : away(group.gap)],
  )

describe("chapters", () => {
  it("leave out what is drawn flat, and break around it", () => {
    const rows = [
      block(1, "/repo", 0),
      item(2, "/repo", MINUTE, TURN, false, false, true),
      block(3, "/repo", 2 * MINUTE),
      block(4, "/repo", 3 * MINUTE),
    ]
    expect(shape(chaptered(rows, 15 * MINUTE, HOME))).toEqual([["repo", [1], null], "flat 2", ["repo", [3, 4], null]])
  })

  it("stay together through subfolders and home, and break on another project", () => {
    const rows = [
      block(1, HOME, 0),
      block(2, `${HOME}/app`, MINUTE),
      block(3, `${HOME}/app/src`, 2 * MINUTE),
      turn(4, `${HOME}/app`, 3 * MINUTE),
      block(5, HOME, 4 * MINUTE),
      block(6, `${HOME}/other`, 5 * MINUTE),
    ]
    expect(shape(chaptered(rows, 15 * MINUTE, HOME))).toEqual([
      ["app", [1, 2, 3, 4, 5], null],
      ["other", [6], null],
    ])
  })

  it("break after a long gap and at a divider", () => {
    const rows: Row<null>[] = [
      block(1, "/repo", 0),
      block(2, "/repo", 20 * MINUTE),
      {
        _tag: "divider",
        key: "d",
        at: 21 * MINUTE - 1,
        divider: { startedAt: 0n, label: "Shell restarted", clears: false, tone: null, hover: null },
      },
      block(4, "/repo", 21 * MINUTE),
    ]
    expect(shape(chaptered(rows, 15 * MINUTE, HOME))).toEqual([
      ["repo", [1], null],
      ["repo", [2], "20m"],
      "divider",
      ["repo", [4], null],
    ])
    expect(shape(chaptered(rows.slice(0, 2), 0, HOME))).toEqual([["repo", [1, 2], null]])
  })

  it("sum up what each source added and when, with failures", () => {
    const [chapter] = chaptered(
      [block(1, "/repo", 0), block(2, "/repo", MINUTE, true), turn(3, "/repo", 2 * MINUTE)],
      0,
      HOME,
    )
    const clock = (at: number) => `t+${Math.floor(at / MINUTE)}`
    expect(summaryOf(chapter as Chapter<null>, clock)).toBe("2 commands, 1 failed · 1 Claude turn · t+0–t+2")
    const [stopped] = chaptered(
      [block(1, "/repo", 0, true), block(2, "/repo", MINUTE, false, true), block(3, "/repo", 2 * MINUTE, false, true)],
      0,
      HOME,
    )
    expect(summaryOf(stopped as Chapter<null>, clock)).toBe("3 commands, 1 failed, 2 stopped · t+0–t+2")
    const [home] = chaptered([block(1, HOME, 0)], 0, HOME)
    expect(titleOf(home as Chapter<null>)).toBe("Home")
    expect(summaryOf(home as Chapter<null>, clock)).toBe("1 command · t+0")
  })

  it("say how long you were away the way you'd say it", () => {
    expect(away(14 * MINUTE)).toBe("14m")
    expect(away(125 * MINUTE)).toBe("2h 5m")
    expect(away(120 * MINUTE)).toBe("2h")
    expect(away(27 * 60 * MINUTE)).toBe("1d 3h")
  })
})
