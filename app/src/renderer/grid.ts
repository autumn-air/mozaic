import type { Cursor } from "../generated/mozaic_terminal.ts"
import { decodeFrame } from "./frame.ts"
import { type Metrics, Painter } from "./painter.ts"
import type { Palette } from "./palette.ts"
import { Screen } from "./screen.ts"
import { lineAt, type Point, type Selection, selectedText, wordAt } from "./selection.ts"

export class Grid {
  readonly screen = new Screen()
  private readonly painter: Painter
  private selection: Selection | undefined
  private start: Point | undefined
  private waiting = 0

  constructor(
    private readonly canvas: HTMLCanvasElement,
    private readonly metrics: Metrics,
    palette: Palette,
    cursor: Cursor,
    private readonly painted: (screen: Screen) => void,
  ) {
    this.painter = new Painter(canvas, metrics, palette, cursor)
  }

  receive(bytes: Uint8Array) {
    const frame = decodeFrame(bytes)
    if (frame.full) this.selection = undefined
    this.screen.apply(frame)
    this.schedule()
  }

  zoom(scale: number) {
    if (this.painter.scale === scale) return
    this.painter.scale = scale
    this.screen.reshaped = true
    this.schedule()
  }

  pointAt(x: number, y: number): Point {
    const { screen, metrics } = this
    const box = this.canvas.getBoundingClientRect()
    const scale = box.width / (this.canvas.offsetWidth || box.width || 1)
    const row = screen.liveTop + Math.floor((y - box.top) / (metrics.height * scale))
    const column = Math.floor((x - box.left) / (metrics.width * scale))
    return {
      line: Math.min(screen.lastShown(), Math.max(screen.liveTop, row)),
      column: Math.min(screen.columns - 1, Math.max(0, column)),
    }
  }

  press(point: Point, clicks: number) {
    const runs = this.screen.lines[point.line] ?? []
    const picked =
      clicks >= 3 ? lineAt(point.line, this.screen.columns) : clicks === 2 ? wordAt(runs, point) : undefined
    this.start = picked?.anchor ?? point
    this.select(picked)
  }

  drag(point: Point) {
    if (this.start) this.select({ anchor: this.start, focus: point })
  }

  release() {
    this.start = undefined
  }

  clear() {
    if (this.selection) this.select(undefined)
  }

  copied() {
    return this.selection && selectedText(this.screen.lines, this.selection)
  }

  dispose() {
    cancelAnimationFrame(this.waiting)
  }

  private select(selection: Selection | undefined) {
    this.selection = selection
    this.screen.touchAll()
    this.schedule()
  }

  private schedule() {
    this.waiting ||= requestAnimationFrame(() => {
      this.waiting = 0
      this.painter.paint(this.screen, this.selection)
      this.painted(this.screen)
    })
  }
}
