export const MOST_POINTS = 300

export type Span = { readonly low: number; readonly high: number; readonly ticks: readonly number[] }

const niceStep = (rough: number) => {
  const power = 10 ** Math.floor(Math.log10(rough))
  const scaled = rough / power
  return (scaled <= 1 ? 1 : scaled <= 2 ? 2 : scaled <= 5 ? 5 : 10) * power
}

const tidy = (value: number) => Number(value.toPrecision(12))

export const spanOf = (values: readonly number[], fromZero: boolean, wanted = 3): Span => {
  const finite = values.filter(Number.isFinite)
  let low = finite.length === 0 ? 0 : Math.min(...finite)
  let high = finite.length === 0 ? 1 : Math.max(...finite)
  if (fromZero) {
    low = Math.min(low, 0)
    high = Math.max(high, 0)
  }
  if (low === high) {
    if (low === 0) high = 1
    else if (fromZero) high = Math.max(low, 0)
    else {
      low -= 1
      high += 1
    }
  }
  const step = niceStep((high - low) / wanted)
  const bottom = tidy(Math.floor(low / step) * step)
  const top = tidy(Math.ceil(high / step) * step)
  const count = Math.round((top - bottom) / step)
  return { low: bottom, high: top, ticks: Array.from({ length: count + 1 }, (_, at) => tidy(bottom + at * step)) }
}

export const placed = ({ low, high }: Span, value: number, from: number, to: number) =>
  from + ((value - low) / (high - low)) * (to - from)

export const sampled = (values: readonly number[], most = MOST_POINTS): readonly number[] => {
  if (values.length <= most) return values.map((_, at) => at)
  const size = values.length / most
  return Array.from({ length: most }, (_, bucket) => {
    const first = Math.floor(bucket * size)
    const part = values.slice(first, Math.floor((bucket + 1) * size))
    const mean = part.reduce((sum, value) => sum + value, 0) / part.length
    const furthest = part.reduce(
      (best, value, at) => (Math.abs(value - mean) > Math.abs((part[best] ?? mean) - mean) ? at : best),
      0,
    )
    return first + furthest
  })
}

export type Segment = { readonly from: number; readonly to: number }

export const stacks = (series: readonly (readonly number[])[], length: number): readonly (readonly Segment[])[] => {
  const up = new Array<number>(length).fill(0)
  const down = new Array<number>(length).fill(0)
  return series.map((points) =>
    Array.from({ length }, (_, at) => {
      const value = points[at] ?? 0
      const base = value < 0 ? down : up
      const from = base[at] ?? 0
      base[at] = from + value
      return { from, to: from + value }
    }),
  )
}

export const spread = (wanted: readonly number[], gap: number, low: number, high: number): readonly number[] => {
  const order = wanted.map((y, at) => ({ y, at })).sort((a, b) => a.y - b.y)
  const out = new Array<number>(wanted.length).fill(0)
  let last = Number.NEGATIVE_INFINITY
  for (const [rank, { y, at }] of order.entries()) {
    const room = high - (order.length - 1 - rank) * gap
    last = Math.max(Math.min(Math.max(y, low), room), last + gap)
    out[at] = last
  }
  return out
}

export const thinned = (labels: readonly string[], at: (index: number) => number, apart: number) => {
  let last = Number.NEGATIVE_INFINITY
  return labels.flatMap((label, index) => {
    if (index > 0 && labels[index - 1] === label) return []
    const x = at(index)
    if (x - last < apart) return []
    last = x
    return [{ index, label, x }]
  })
}

const NUMBERS = new Intl.NumberFormat("en-US", { maximumFractionDigits: 2 })

export const said = (value: number, unit: string | null) => {
  const number = NUMBERS.format(value)
  if (unit === null || unit === "") return number
  return unit.length === 1 ? `${number}${unit}` : `${number} ${unit}`
}
