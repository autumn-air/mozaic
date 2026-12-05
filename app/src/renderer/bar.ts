import type { Bar, Tone } from "../generated/mozaic_ui.ts"

export const WARN_AT = 75
export const ALARM_AT = 90

export const filled = (percent: number) => Math.max(0, Math.min(100, percent))

export const barTone = ({
  percent,
  warnAt,
  alarmAt,
  tone,
}: Pick<Bar, "percent" | "warnAt" | "alarmAt" | "tone">): Tone => {
  if (tone !== null) return tone
  if (percent >= (alarmAt ?? ALARM_AT)) return "bad"
  return percent >= (warnAt ?? WARN_AT) ? "warn" : "ok"
}
