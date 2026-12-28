import type { Tone } from "../generated/mozaic_ui.ts"
import { toneColor } from "./chartColors.ts"
import { placed, said, sampled } from "./chartScale.ts"

const WIDTH = 72
const HEIGHT = 24
const PAD = 3

export function Sparkline({ values, tone }: { values: readonly number[]; tone: Tone | null }) {
  const shown = sampled(values, WIDTH).map((at) => values[at] ?? 0)
  const first = shown[0]
  const last = shown.at(-1)
  if (first === undefined || last === undefined) return null
  const low = Math.min(...shown)
  const span = { low, high: Math.max(...shown) === low ? low + 1 : Math.max(...shown), ticks: [] }
  const x = (at: number) => (shown.length === 1 ? WIDTH - PAD : PAD + (at / (shown.length - 1)) * (WIDTH - 2 * PAD))
  const y = (value: number) => placed(span, value, HEIGHT - PAD, PAD)
  return (
    <svg
      className="kit-sparkline"
      width={WIDTH}
      height={HEIGHT}
      viewBox={`0 0 ${WIDTH} ${HEIGHT}`}
      role="img"
      aria-label={`Last ${values.length} values, from ${said(first, null)} to ${said(last, null)}`}
      style={{ color: toneColor(tone) }}
    >
      <polyline points={shown.map((value, at) => `${x(at)},${y(value)}`).join(" ")} />
      <circle cx={x(shown.length - 1)} cy={y(last)} r={2.5} />
    </svg>
  )
}
