import type { Progress, RunState } from "../generated/mozaic_ui.ts"
import { secondsLeft } from "./stream.ts"

const SECOND = 1000
const MINUTE = 60 * SECOND
const HOUR = 60 * MINUTE
const JUST_NOW = 2 * SECOND

export const elapsed = (ms: number) => {
  const seconds = Math.floor(Math.max(0, ms) / SECOND)
  const hours = Math.floor(seconds / 3600)
  const minutes = Math.floor(seconds / 60) % 60
  if (hours > 0) return `${hours}h ${String(minutes).padStart(2, "0")}m`
  if (minutes > 0) return `${minutes}m ${String(seconds % 60).padStart(2, "0")}s`
  return `${seconds}s`
}

const coarse = (ms: number) => {
  if (ms < MINUTE) return `${Math.floor(ms / SECOND)}s`
  const minutes = Math.floor(ms / MINUTE) % 60
  return ms < HOUR ? `${minutes}m` : `${Math.floor(ms / HOUR)}h ${String(minutes).padStart(2, "0")}m`
}

export const ticking = (progress: Progress) =>
  progress.since !== null || progress.countsTo !== null || (progress.heard !== null && progress.state === "working")

export const quietFor = (progress: Progress, now: number, quietAfter: number): number | null => {
  if (progress.state !== "working" || progress.heard === null || quietAfter <= 0) return null
  const quiet = now - Number(progress.heard)
  return quiet >= quietAfter * SECOND ? quiet : null
}

export type Line = {
  label: string
  took: string | null
  doing: string | null
  heard: string | null
  quiet: string | null
  step: string | null
  text: string
}

const COMMA_LABELS: readonly string[] = ["Paused"]

const stated = (progress: Progress) =>
  progress.reason === null
    ? progress.label
    : `${progress.label}${COMMA_LABELS.includes(progress.label) ? "," : ":"} ${progress.reason}`

const carryingOn = (until: number, now: number) => {
  const left = secondsLeft(until, now)
  return left > 0 ? `carrying on in ${left}s` : "carrying on"
}

export const lineOf = (progress: Progress, now: number, quietAfter: number): Line => {
  const took = progress.since === null ? null : elapsed(now - Number(progress.since))
  const silence = quietFor(progress, now, quietAfter)
  const quiet = silence === null ? null : `No activity for ${coarse(silence)}`
  const heard =
    progress.heard === null || progress.state !== "working" || quiet !== null
      ? null
      : now - Number(progress.heard) < JUST_NOW
        ? "updated just now"
        : `updated ${elapsed(now - Number(progress.heard))} ago`
  const line = {
    label: stated(progress),
    took,
    doing: progress.countsTo === null ? progress.doing : carryingOn(Number(progress.countsTo), now),
    heard,
    quiet,
    step: progress.step,
  }
  const text = [line.label, line.took, line.doing, line.step, line.quiet ?? line.heard]
    .filter((part): part is string => part !== null)
    .join(" · ")
  return { ...line, text }
}

const WORST_FIRST: readonly RunState[] = ["waiting", "failed", "working", "stopped", "cancelled", "done", "idle"]

export const worstOf = <T extends { readonly progress: Progress }>(standings: readonly T[]): T | null =>
  standings.reduce<T | null>(
    (worst, each) =>
      worst === null || WORST_FIRST.indexOf(each.progress.state) < WORST_FIRST.indexOf(worst.progress.state)
        ? each
        : worst,
    null,
  )
