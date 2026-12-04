import type { Meter } from "../generated/mozaic_ui.ts"
import type { Status } from "./output.ts"

const compact = (count: number) => {
  if (count < 1000) return String(count)
  const [scale, suffix] = count < 1_000_000 ? [1000, "k"] : [1_000_000, "M"]
  const scaled = count / scale
  return `${scaled < 10 ? Number(scaled.toFixed(1)) : Math.round(scaled)}${suffix}`
}

const money = (amount: number, currency: string) => {
  const format = new Intl.NumberFormat("en-US", { style: "currency", currency, maximumFractionDigits: 2 })
  return amount > 0 && amount < 0.01 ? `<${format.format(0.01)}` : format.format(amount)
}

export const PIE_FROM = 0.5

export const fractionUsed = (used: number, size: number) => (size > 0 ? Math.min(used / size, 1) : 0)

export type Measured = {
  used: number
  size: number
  tone: Status["tone"]
  title: string
}

export const measured = (meter: Meter): Measured => {
  const used = Number(meter.used)
  const size = Number(meter.size)
  const fraction = fractionUsed(used, size)
  const left = Math.round((1 - fraction) * 100)
  const tone = left <= 10 ? "bad" : left <= 20 ? "warn" : "muted"
  const cost = meter.cost && money(meter.cost.amount, meter.cost.currency)
  const summary = [
    `${used.toLocaleString("en-US")} of ${size.toLocaleString("en-US")} tokens`,
    `${left}% left`,
    cost && `${cost} API cost`,
  ]
    .filter(Boolean)
    .join(" · ")
  const lines = (meter.breakdown ?? []).map((line) => `${line.label}: ${money(line.cost.amount, line.cost.currency)}`)
  const title = [summary, ...lines].join("\n")
  return { used, size, tone, title }
}

export type Detail = {
  used: number
  size: number
  left: number
  tokens: string
  cost: string | null
  lines: { label: string; cost: string }[]
}

export const detailed = (meter: Meter): Detail => {
  const used = Number(meter.used)
  const size = Number(meter.size)
  return {
    used,
    size,
    left: Math.round((1 - fractionUsed(used, size)) * 100),
    tokens: `${compact(used)} of ${compact(size)} tokens`,
    cost: meter.cost ? money(meter.cost.amount, meter.cost.currency) : null,
    lines: (meter.breakdown ?? []).map((line) => ({
      label: line.label,
      cost: money(line.cost.amount, line.cost.currency),
    })),
  }
}
