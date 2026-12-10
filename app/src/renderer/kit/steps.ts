export type Bounds = { readonly min: number | null; readonly max: number | null; readonly step: number }

const NEAR = 1e-9

export const within = ({ min, max }: Bounds, value: number) =>
  Math.min(max ?? Number.POSITIVE_INFINITY, Math.max(min ?? Number.NEGATIVE_INFINITY, value))

export const stepped = (bounds: Bounds, value: number, by: 1 | -1) => {
  const { step } = bounds
  const next = by > 0 ? (Math.floor(value / step + NEAR) + 1) * step : (Math.ceil(value / step - NEAR) - 1) * step
  return within(bounds, next)
}

export const atEnd = ({ min, max }: Bounds, value: number, by: 1 | -1) =>
  by > 0 ? max !== null && value >= max : min !== null && value <= min

export const typedNumber = (bounds: Bounds, text: string): number | null => {
  const number = Number(text.trim())
  return text.trim() === "" || !Number.isFinite(number) ? null : within(bounds, Math.round(number))
}
