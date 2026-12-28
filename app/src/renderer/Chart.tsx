import { useId, useRef, useState } from "react"
import type { Chart } from "../generated/mozaic_ui.ts"
import { seriesColor } from "./chartColors.ts"
import { HEIGHT, nameSpots, nearest, type Plot, pathOf, plotted } from "./chartPlot.ts"
import { said, stacks, thinned } from "./chartScale.ts"
import { tip } from "./kit/tip.ts"
import { useWidth } from "./useWidth.ts"

const WIDTH = 460
const LABEL_APART = 40
const BAR_SHARE = 0.6

function Grid({ plot, grid }: { plot: Plot; grid: boolean }) {
  return (
    <g className="kit-chart-axis">
      {plot.span.ticks.map((tick) => (
        <g key={tick}>
          {grid && <line x1={plot.left} x2={plot.right} y1={plot.y(tick)} y2={plot.y(tick)} />}
          <text x={plot.left - 6} y={plot.y(tick)} textAnchor="end" dominantBaseline="middle">
            {said(tick, plot.unit)}
          </text>
        </g>
      ))}
      {thinned(plot.labels, plot.x, LABEL_APART).map(({ index, label, x }) => (
        <text key={index} x={x} y={HEIGHT - 6} textAnchor="middle">
          {label}
        </text>
      ))}
    </g>
  )
}

function Lines({ plot, area }: { plot: Plot; area: boolean }) {
  const [only] = plot.lines
  const spots = plot.lines.length > 1 ? nameSpots(plot) : []
  return (
    <g>
      {area && plot.lines.length === 1 && only !== undefined && plot.labels.length > 1 && (
        <path
          className="kit-chart-area"
          style={{ fill: only.color }}
          d={`${pathOf(plot, only.values)}L${plot.x(plot.labels.length - 1)},${plot.bottom}L${plot.x(0)},${plot.bottom}Z`}
        />
      )}
      {plot.lines.map((line, turn) => (
        <g key={line.key}>
          <path className="kit-chart-line" style={{ stroke: line.color }} d={pathOf(plot, line.values)} />
          {line.values.filter(Number.isFinite).length === 1 && (
            <circle
              style={{ fill: line.color }}
              cx={plot.x(line.values.findIndex(Number.isFinite))}
              cy={plot.y(line.values.find(Number.isFinite) ?? 0)}
              r={3}
            />
          )}
          {spots[turn] !== undefined && (
            <text
              className="kit-chart-name"
              style={{ fill: line.color }}
              x={plot.right + 8}
              y={spots[turn]}
              dominantBaseline="middle"
            >
              {line.label}
            </text>
          )}
        </g>
      ))}
    </g>
  )
}

function Bars({ plot, stacked }: { plot: Plot; stacked: boolean }) {
  const slot = (plot.right - plot.left) / Math.max(1, plot.labels.length)
  const wide = slot * BAR_SHARE
  const piles = stacks(
    plot.lines.map(({ values }) => values.map((value) => value || 0)),
    plot.labels.length,
  )
  const each = stacked ? wide : wide / Math.max(1, plot.lines.length)
  return (
    <g>
      {plot.lines.map((line, turn) =>
        line.values.map((value, at) => {
          if (!Number.isFinite(value)) return null
          const pile = piles[turn]?.[at]
          const from = stacked ? (pile?.from ?? 0) : 0
          const to = stacked ? (pile?.to ?? 0) : value
          return (
            <rect
              key={`${line.key}:${plot.x(at)}`}
              style={{ fill: line.color }}
              x={plot.x(at) - wide / 2 + (stacked ? 0 : turn * each)}
              y={Math.min(plot.y(from), plot.y(to))}
              width={Math.max(1, each - (stacked ? 0 : 1))}
              height={Math.abs(plot.y(from) - plot.y(to))}
              rx={2}
            />
          )
        }),
      )}
    </g>
  )
}

const seriesColorAt = ({ series }: Chart, turn: number) => {
  const each = series[turn]
  return each === undefined ? undefined : seriesColor(each, turn)
}

function Sideways({ chart, at, onPoint }: { chart: Chart; at: number | null; onPoint: (at: number | null) => void }) {
  const labels = chart.x?.labels ?? []
  const unit = chart.x?.unit ?? null
  const series = chart.series.map(({ points }) => points.map(Number))
  const rows = Math.max(0, ...series.map((points) => points.length))
  const piled = chart.stacked ? stacks(series, rows) : null
  const all = piled === null ? series.flat() : piled.flat().map(({ to }) => to)
  const most = Math.max(...all.map(Math.abs), 0) || 1
  return (
    <ul className="kit-chart-rows" aria-hidden="true">
      {Array.from({ length: rows }, (_, row) => {
        const label = labels[row] ?? `${row + 1}`
        const labelled = `${row}:${label}`
        const values = series.map((points) => points[row] ?? 0)
        return (
          <li key={labelled} data-pointed={at === row || undefined} onPointerEnter={() => onPoint(row)}>
            <span className="kit-chart-row-name" {...tip(label)}>
              {label}
            </span>
            <span className="kit-chart-tracks" data-stacked={chart.stacked || undefined}>
              {values.map((value, turn) => (
                <span
                  key={chart.series[turn]?.label ?? turn}
                  className="kit-chart-track"
                  style={{
                    width: `${(Math.abs(value) / most) * 100}%`,
                    background: seriesColorAt(chart, turn),
                  }}
                />
              ))}
            </span>
            <span className="kit-chart-row-value">
              {said(
                values.reduce((sum, value) => sum + value, 0),
                unit,
              )}
            </span>
          </li>
        )
      })}
    </ul>
  )
}

const rowKey = (chart: Chart, row: number) => `${row}:${chart.x?.labels[row]}`

const pointLines = (chart: Chart, at: number, label: string) =>
  [
    label,
    ...chart.series.flatMap((each) => {
      const value = each.points[at]
      if (value === undefined) return []
      const amount = said(Number(value), chart.x?.unit ?? null)
      return [chart.series.length > 1 ? `${each.label} ${amount}` : amount]
    }),
  ] as const

export function ChartView({ chart }: { chart: Chart }) {
  const held = useRef<HTMLDivElement>(null)
  const width = useWidth(held, WIDTH)
  const [at, setAt] = useState<number | null>(null)
  const summary = useId()
  const sideways = chart.kind === "barsSideways"
  const plot = plotted(chart, width, (tick) => said(tick, chart.x?.unit ?? null))
  const count = sideways ? Math.max(0, ...chart.series.map(({ points }) => points.length)) : plot.labels.length
  const empty = chart.series.every(({ points }) => points.length === 0)
  const pointed =
    at === null || at >= count
      ? null
      : pointLines(
          chart,
          sideways ? at : (plot.indices[at] ?? at),
          (sideways ? chart.x?.labels[at] : plot.labels[at]) ?? `${at + 1}`,
        )
  const keyed = chart.series.length > 1 && chart.kind !== "line"
  return (
    <figure className="kit-chart">
      <figcaption className="kit-chart-title">{chart.title}</figcaption>
      <span id={summary} className="kit-hidden">
        {chart.summary}
      </span>
      <div
        ref={held}
        className="kit-chart-body"
        onPointerLeave={() => setAt(null)}
        onPointerMove={(event) => {
          if (sideways) return
          const box = event.currentTarget.getBoundingClientRect()
          setAt(nearest(plot, event.clientX - box.left))
        }}
      >
        {!empty && (
          <input
            type="range"
            className="kit-chart-keys"
            aria-label={`${chart.title}, point`}
            aria-describedby={summary}
            aria-valuetext={pointed?.join(", ")}
            min={0}
            max={count - 1}
            value={at ?? count - 1}
            onFocus={() => setAt(count - 1)}
            onBlur={() => setAt(null)}
            onChange={(event) => setAt(Number(event.target.value))}
            onKeyDown={(event) => {
              if (event.key !== "Escape" || at === null) return
              event.stopPropagation()
              setAt(null)
            }}
          />
        )}
        {empty ? (
          <p className="hint">No data</p>
        ) : sideways ? (
          <Sideways chart={chart} at={at} onPoint={setAt} />
        ) : (
          <svg width="100%" height={HEIGHT} viewBox={`0 0 ${width} ${HEIGHT}`} aria-hidden="true">
            <Grid plot={plot} grid={chart.grid !== false} />
            {chart.kind === "line" ? (
              <Lines plot={plot} area={chart.area !== false} />
            ) : (
              <Bars plot={plot} stacked={chart.stacked} />
            )}
            {at !== null && at < count && chart.kind === "line" && (
              <g className="kit-chart-pointer">
                <line x1={plot.x(at)} x2={plot.x(at)} y1={plot.top} y2={plot.bottom} />
                {plot.lines.map((line, turn) => {
                  const value = line.values[at]
                  if (value === undefined || !Number.isFinite(value)) return null
                  return <circle key={line.key} style={{ fill: line.color }} cx={plot.x(at)} cy={plot.y(value)} r={4} />
                })}
              </g>
            )}
          </svg>
        )}
        {pointed !== null && !empty && (
          <div
            className="kit-chart-tip"
            style={sideways ? undefined : { left: `${(plot.x(at ?? 0) / width) * 100}%` }}
            data-side={!sideways && plot.x(at ?? 0) > width / 2 ? "left" : "right"}
          >
            {pointed.map((line, place) => (
              <span key={line} data-head={place === 0 || undefined}>
                {line}
              </span>
            ))}
          </div>
        )}
      </div>
      {keyed && (
        <ul className="kit-chart-key">
          {chart.series.map((each, turn) => (
            <li key={each.label}>
              <span style={{ background: seriesColorAt(chart, turn) }} />
              {each.label}
            </li>
          ))}
        </ul>
      )}
      <table className="kit-hidden">
        <caption>{chart.title}</caption>
        <thead>
          <tr>
            <th scope="col">Point</th>
            {chart.series.map((each) => (
              <th key={each.label} scope="col">
                {each.label}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {Array.from({ length: Math.max(0, ...chart.series.map(({ points }) => points.length)) }, (_, row) => (
            <tr key={rowKey(chart, row)}>
              <th scope="row">{chart.x?.labels[row] ?? row + 1}</th>
              {chart.series.map((each) => (
                <td key={each.label}>
                  {each.points[row] === undefined ? "" : said(Number(each.points[row]), chart.x?.unit ?? null)}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </figure>
  )
}
