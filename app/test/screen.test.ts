import { describe, expect, it } from "vitest"
import type { Frame, Run } from "../src/renderer/frame.ts"
import { firstFitting, Screen } from "../src/renderer/screen.ts"

const text = (value: string): Run => ({ cells: value.length, fg: 256, bg: 257, flags: 0, text: value })

const frame = (changes: Partial<Frame>): Frame => ({
  columns: 10,
  rows: 4,
  cursor: { line: 0, column: 0, visible: true },
  altScreen: false,
  liveTop: 0,
  mouse: "off",
  emptyInput: false,
  full: false,
  lines: [],
  ...changes,
})

describe("the screen", () => {
  it("starts over on a full frame and changes only the listed lines after", () => {
    const screen = new Screen()
    screen.apply(frame({ full: true, lines: [{ line: 0, runs: [text("$ ls")] }] }))
    expect(screen.lines).toHaveLength(4)
    expect(screen.reshaped).toBe(true)
    screen.takeDirty()
    screen.apply(frame({ cursor: { line: 2, column: 0, visible: true }, lines: [{ line: 1, runs: [text("a.txt")] }] }))
    expect(screen.lines[0]).toEqual([text("$ ls")])
    expect(screen.lines[1]).toEqual([text("a.txt")])
    expect(screen.takeDirty().sort()).toEqual([0, 1, 2])
  })

  it("shows rows down to the cursor, or further when something is drawn below it", () => {
    const screen = new Screen()
    screen.apply(frame({ full: true, cursor: { line: 1, column: 0, visible: true } }))
    expect(screen.lastShown()).toBe(1)
    screen.apply(frame({ lines: [{ line: 3, runs: [text("status")] }], cursor: { line: 1, column: 0, visible: true } }))
    expect(screen.lastShown()).toBe(3)
    screen.apply(frame({ lines: [{ line: 3, runs: [{ ...text("  "), flags: 1 }] }] }))
    expect(screen.lastShown()).toBe(3)
  })

  it("shows nothing above the live area, and reshapes when it moves", () => {
    const screen = new Screen()
    screen.apply(frame({ full: true, liveTop: 2, cursor: { line: 2, column: 2, visible: true } }))
    expect(screen.lastShown()).toBe(2)
    screen.reshaped = false
    screen.apply(frame({ liveTop: 3, cursor: { line: 1, column: 0, visible: true } }))
    expect(screen.reshaped).toBe(true)
    expect(screen.lastShown()).toBe(3)
  })

  it("knows the shell waits on an empty input until a key is sent or a frame says otherwise", () => {
    const screen = new Screen()
    screen.apply(frame({ full: true, emptyInput: true }))
    expect(screen.emptyInput).toBe(true)
    screen.typed()
    expect(screen.emptyInput).toBe(false)
    screen.apply(frame({ emptyInput: true }))
    expect(screen.emptyInput).toBe(true)
    screen.apply(frame({ emptyInput: false }))
    expect(screen.emptyInput).toBe(false)
  })

  it("shows every row of the alternate screen", () => {
    const screen = new Screen()
    screen.apply(frame({ full: true, altScreen: true }))
    expect(screen.lastShown()).toBe(3)
  })

  it("measures the blank cells after the cursor up to a right-hand prompt or the line's end", () => {
    const screen = new Screen()
    screen.apply(
      frame({ full: true, cursor: { line: 0, column: 2, visible: true }, lines: [{ line: 0, runs: [text("$ ")] }] }),
    )
    expect(screen.roomAfterCursor()).toBe(8)
    screen.apply(
      frame({
        cursor: { line: 0, column: 2, visible: true },
        lines: [{ line: 0, runs: [text("$    "), text(" 9:41")] }],
      }),
    )
    expect(screen.roomAfterCursor()).toBe(4)
  })

  it("picks the first hint that fits the room, or none", () => {
    expect(firstFitting(30, ["Type @ for Claude, ? to search", "@ Claude · ? search"])).toBe("@ Claude · ? search")
    expect(firstFitting(40, ["Type @ for Claude, ? to search", "@ Claude · ? search"])).toBe(
      "Type @ for Claude, ? to search",
    )
    expect(firstFitting(10, ["Type @ for Claude, ? to search", "@ Claude · ? search"])).toBeUndefined()
  })
})
