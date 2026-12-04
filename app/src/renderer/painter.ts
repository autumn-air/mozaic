import type { Cursor as CursorShape } from "../generated/mozaic_terminal.ts"
import type { Run } from "./frame.ts"
import { color, type Palette } from "./palette.ts"
import type { Screen } from "./screen.ts"
import { columnsOn, type Selection } from "./selection.ts"

const INVERSE = 1
const BOLD = 2
const ITALIC = 4
const UNDERLINE = 8
const DIM = 128
const HIDDEN = 256
const STRIKEOUT = 512
const BACKGROUND = 257

export type Metrics = { width: number; height: number; baseline: number; font: string; size: number }

export const measure = (family: string, size: number): Metrics => {
  const context = document.createElement("canvas").getContext("2d")
  if (!context) throw new Error("no 2D canvas")
  context.font = `${size}px ${family}`
  const height = Math.round(size * 1.4)
  return { width: context.measureText("M").width, height, baseline: Math.round(height * 0.74), font: family, size }
}

const graphemes = new Intl.Segmenter(undefined, { granularity: "grapheme" })
const ascii = /^[\x20-\x7e]*$/

export class Painter {
  private shown = 0
  scale = 1
  private readonly context: CanvasRenderingContext2D

  constructor(
    private readonly canvas: HTMLCanvasElement,
    private readonly metrics: Metrics,
    private readonly palette: Palette,
    private readonly cursorShape: CursorShape,
  ) {
    const context = canvas.getContext("2d")
    if (!context) throw new Error("no 2D canvas")
    this.context = context
  }

  paint(screen: Screen, selection: Selection | undefined) {
    const top = screen.liveTop
    const last = screen.lastShown()
    const count = last - top + 1
    if (screen.reshaped || count !== this.shown) {
      screen.reshaped = false
      screen.takeDirty()
      this.size(screen.columns, count)
      for (let line = top; line <= last; line++) this.row(screen, line, selection)
      return
    }
    for (const line of screen.takeDirty()) if (line >= top && line <= last) this.row(screen, line, selection)
  }

  private size(columns: number, count: number) {
    const ratio = devicePixelRatio * this.scale
    const width = columns * this.metrics.width
    const height = count * this.metrics.height
    this.shown = count
    this.canvas.width = Math.ceil(width * ratio)
    this.canvas.height = Math.ceil(height * ratio)
    this.canvas.style.width = `${width}px`
    this.canvas.style.height = `${height}px`
    this.context.setTransform(ratio, 0, 0, ratio, 0, 0)
  }

  private row(screen: Screen, line: number, selection: Selection | undefined) {
    const { context, metrics, palette } = this
    const y = (line - screen.liveTop) * metrics.height
    const runs = screen.lines[line] ?? []
    context.clearRect(0, y, screen.columns * metrics.width, metrics.height)
    this.place(runs, (run, x) => this.background(run, x, y))
    const selected = selection && columnsOn(selection, line, screen.columns)
    if (selected) {
      const [from, to] = selected
      context.fillStyle = palette.selection
      context.fillRect(from * metrics.width, y, (to - from + 1) * metrics.width, metrics.height)
    }
    this.place(runs, (run, x) => this.text(run, x, y))
    const { cursor } = screen
    if (cursor.visible && cursor.line === line) {
      const x = cursor.column * metrics.width
      context.fillStyle = palette.cursor
      if (this.cursorShape === "bar") context.fillRect(x, y, 2, metrics.height)
      else if (this.cursorShape === "underline") context.fillRect(x, y + metrics.height - 2, metrics.width, 2)
      else {
        context.globalAlpha = 0.55
        context.fillRect(x, y, metrics.width, metrics.height)
        context.globalAlpha = 1
      }
    }
  }

  private place(runs: readonly Run[], draw: (run: Run, x: number) => void) {
    let column = 0
    for (const run of runs) {
      draw(run, column * this.metrics.width)
      column += run.cells
    }
  }

  private background(run: Run, x: number, y: number) {
    const inverse = (run.flags & INVERSE) !== 0
    if (!inverse && run.bg === BACKGROUND) return
    this.context.fillStyle = color(this.palette, inverse ? run.fg : run.bg)
    this.context.fillRect(x, y, run.cells * this.metrics.width, this.metrics.height)
  }

  private text(run: Run, x: number, y: number) {
    const { context, metrics, palette } = this
    const inverse = (run.flags & INVERSE) !== 0
    if (run.text.trim() === "" || run.flags & HIDDEN) return
    context.font = `${run.flags & ITALIC ? "italic " : ""}${run.flags & BOLD ? "600 " : ""}${metrics.size}px ${metrics.font}`
    context.fillStyle = color(palette, inverse ? run.bg : run.fg)
    context.globalAlpha = run.flags & DIM ? 0.6 : 1
    if (ascii.test(run.text)) {
      context.fillText(run.text, x, y + metrics.baseline)
    } else {
      let cell = 0
      for (const { segment } of graphemes.segment(run.text)) {
        context.fillText(segment, x + cell++ * metrics.width, y + metrics.baseline)
      }
    }
    context.globalAlpha = 1
    const width = run.cells * metrics.width
    if (run.flags & UNDERLINE) context.fillRect(x, y + metrics.baseline + 2, width, 1)
    if (run.flags & STRIKEOUT) context.fillRect(x, y + Math.round(metrics.height / 2), width, 1)
  }
}
