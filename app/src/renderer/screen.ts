import type { Cursor, Frame, MouseMode, Run } from "./frame.ts"

const BACKGROUND = 257
const INVERSE = 1

const hasContent = (runs: Run[]) =>
  runs.some((run) => run.text.trim() !== "" || run.bg !== BACKGROUND || (run.flags & INVERSE) !== 0)

export const firstFitting = (room: number, texts: readonly string[]) => texts.find((text) => text.length < room)

export class Screen {
  columns = 0
  lines: Run[][] = []
  cursor: Cursor = { line: 0, column: 0, visible: false }
  altScreen = false
  liveTop = 0
  mouse: MouseMode = "off"
  emptyInput = false
  reshaped = true
  readonly dirty = new Set<number>()

  apply(frame: Frame) {
    if (frame.full) this.lines = Array.from({ length: frame.rows }, () => [])
    this.reshaped ||= frame.full || frame.altScreen !== this.altScreen || frame.liveTop !== this.liveTop
    this.columns = frame.columns
    this.altScreen = frame.altScreen
    this.liveTop = frame.liveTop
    this.mouse = frame.mouse
    this.emptyInput = frame.emptyInput
    this.dirty.add(this.cursor.line)
    this.cursor = frame.cursor
    this.dirty.add(this.cursor.line)
    for (const { line, runs } of frame.lines) {
      if (line >= this.lines.length) continue
      this.lines[line] = runs
      this.dirty.add(line)
    }
  }

  typed() {
    this.emptyInput = false
  }

  roomAfterCursor() {
    const { line, column } = this.cursor
    let at = 0
    for (const run of this.lines[line] ?? []) {
      const end = at + run.cells
      if (end > column) {
        const from = Math.max(0, column - at)
        const filled = run.text.slice(from).search(/\S/)
        if (filled >= 0) return at + from + filled - column
      }
      at = end
    }
    return this.columns - column
  }

  lastShown() {
    if (this.altScreen) return this.lines.length - 1
    for (let line = this.lines.length - 1; line > this.cursor.line; line--) {
      if (hasContent(this.lines[line] ?? [])) return line
    }
    return Math.max(this.cursor.line, this.liveTop)
  }

  touchAll() {
    for (let line = 0; line < this.lines.length; line++) this.dirty.add(line)
  }

  takeDirty() {
    const lines = [...this.dirty]
    this.dirty.clear()
    return lines
  }
}
