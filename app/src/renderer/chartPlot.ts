import type { Chart } from "../generated/mozaic_ui.ts"
import { seriesColor } from "./chartColors.ts"
import { placed, type Span, sampled, spanOf, spread, stacks } from "./chartScale.ts"

export const HEIGHT = 180
const TOP = 10
const BOTTOM = 22
const LETTER = 6.5
const NAME_GAP = 14

export type Line = {
  readonly key: string
  readonly label: string
  readonly color: string
  readonly values: readonly number[]
}

export type Plot = {
  readonly lines: readonly Line[]
  readonly indices: readonly number[]
  readonly labels: readonly string[]
  readonly unit: string | null
  readonly span: Span
  readonly left: number
  readonly right: number
  readonly top: number
  readonly bottom: number
  readonly x: (at: number) => number
  readonly y: (value: number) => number
}

const clipped = (name: string, room: number) => {
  const most = Math.max(3, Math.floor(room / LETTER))
  return name.length > most ? `${name.slice(0, most - 1)}…` : name
}

export const plotted = (chart: Chart, width: number, said: (value: number) => string): Plot => {
  const series = chart.series.map(({ points }) => points.map(Number))
  const kept = sampled(series[0] ?? [])
  const length = Math.max(0, ...series.map((points) => points.length))
  const at = length > kept.length && (series[0]?.length ?? 0) > kept.length ? kept : Array.from({ length }, (_, i) => i)
  const lines = chart.series.map((each, turn) => ({
    key: `${turn}-${each.label}`,
    label: each.label,
    color: seriesColor(each, turn),
    values: at.map((index) => series[turn]?.[index] ?? Number.NaN),
  }))
  const bars = chart.kind === "bars"
  const stacked =
    bars && chart.stacked
      ? stacks(
          lines.map(({ values }) => values.map((v) => v || 0)),
          at.length,
        )
      : null
  const all = stacked === null ? lines.flatMap(({ values }) => values) : stacked.flat().flatMap((s) => [s.from, s.to])
  const span = spanOf(all, bars)
  const left = Math.max(...span.ticks.map((tick) => said(tick).length), 1) * LETTER + 8
  const names = !bars && lines.length > 1
  const room = names ? Math.min(width * 0.3, Math.max(...lines.map(({ label }) => label.length)) * LETTER) : 0
  const right = width - (names ? room + 12 : 6)
  const bottom = HEIGHT - BOTTOM
  const labels = at.map((index) => chart.x?.labels[index] ?? `${index + 1}`)
  const inner = Math.max(1, right - left)
  const x = (index: number) =>
    bars
      ? left + ((index + 0.5) * inner) / Math.max(1, at.length)
      : at.length <= 1
        ? left + inner / 2
        : left + (index * inner) / (at.length - 1)
  return {
    lines: names ? lines.map((line) => ({ ...line, label: clipped(line.label, room) })) : lines,
    indices: at,
    labels,
    unit: chart.x?.unit ?? null,
    span,
    left,
    right,
    top: TOP,
    bottom,
    x,
    y: (value) => placed(span, value, bottom, TOP),
  }
}

export const pathOf = ({ x, y }: Plot, values: readonly number[]) => {
  let drawing = false
  return values
    .map((value, at) => {
      if (!Number.isFinite(value)) {
        drawing = false
        return ""
      }
      const command = drawing ? "L" : "M"
      drawing = true
      return `${command}${x(at)},${y(value)}`
    })
    .join("")
}

export const nameSpots = (plot: Plot): readonly number[] =>
  spread(
    plot.lines.map(({ values }) => plot.y(values.findLast(Number.isFinite) ?? plot.span.low)),
    NAME_GAP,
    plot.top,
    plot.bottom,
  )

export const nearest = ({ x, labels }: Plot, pointed: number): number =>
  labels.reduce((best, _, at) => (Math.abs(x(at) - pointed) < Math.abs(x(best) - pointed) ? at : best), 0)
