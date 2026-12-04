import type { ActivityItem, ActivityKind, ActivityRecord } from "../generated/mozaic_window.ts"

export const FIRST = 200
export const KEPT = 2000
const SUMMARY_LENGTH = 160

export type Kept = { readonly key: number; readonly item: ActivityItem }

export const appended = (kept: readonly Kept[], items: readonly ActivityItem[], limit = KEPT): readonly Kept[] => {
  const last = kept.at(-1)?.key ?? 0
  return [...kept, ...items.map((item, at) => ({ key: last + at + 1, item }))].slice(-limit)
}

const named = (pkg: string) => pkg.replace(/^mozaic:/, "")

const packageOf = (type: string) => type.split("/")[0] ?? type

const own = (record: ActivityRecord, pkg: string) => record.typ.startsWith(`${pkg}/`)

export const titleOf = (record: ActivityRecord, pkg: string) => {
  const type = record.typ.replace(/#reply$/, "")
  return own(record, pkg) ? type.slice(pkg.length + 1) : named(type)
}

export const whoOf = (record: ActivityRecord, pkg: string) => {
  if (record.kind !== "request") return undefined
  return own(record, pkg) ? `from ${named(record.source)}` : `to ${named(packageOf(record.typ))}`
}

const parsed = (payload: string): unknown => {
  try {
    return JSON.parse(payload)
  } catch {
    return payload
  }
}

const answered = (value: unknown) =>
  typeof value === "object" && value !== null && "_tag" in value && "value" in value ? value.value : value

const oneLine = (value: unknown) => {
  const text = value === null || value === undefined ? "" : typeof value === "string" ? value : JSON.stringify(value)
  const flat = text.replace(/\s+/g, " ").trim()
  return flat.length > SUMMARY_LENGTH ? `${flat.slice(0, SUMMARY_LENGTH - 1)}…` : flat
}

const ANSWERS: readonly ActivityKind[] = ["reply", "refused", "failed"]

export const summaryOf = (record: ActivityRecord) => {
  const value = parsed(record.payload)
  return oneLine(ANSWERS.includes(record.kind) ? answered(value) : value)
}

export const payloadOf = (record: ActivityRecord) => {
  const value = parsed(record.payload)
  return typeof value === "string" ? value : JSON.stringify(value, null, 2)
}

export const TONES: Record<ActivityKind, string> = {
  fact: "info",
  request: "idle",
  reply: "ok",
  refused: "warn",
  failed: "bad",
}

export const matches = (item: ActivityItem, filter: string) => {
  const wanted = filter.trim().toLowerCase()
  if (wanted === "") return true
  const text = item._tag === "line" ? item.value : [item.kind, item.typ, item.source, item.strm, item.payload].join(" ")
  return text.toLowerCase().includes(wanted)
}

const recordOf = ({ item }: Kept) => (item._tag === "record" ? item : undefined)

export const answerTo = (kept: readonly Kept[], record: ActivityRecord) =>
  kept.map(recordOf).find((each) => each?.causedBy === record.event)

export const causeOf = (kept: readonly Kept[], record: ActivityRecord) =>
  record.causedBy === null ? undefined : kept.map(recordOf).find((each) => each?.event === record.causedBy)

export const timeOf = (ts: bigint) =>
  new Date(Number(ts)).toLocaleTimeString([], { hour: "numeric", minute: "2-digit", second: "2-digit" })

export const dateOf = (ts: bigint) => new Date(Number(ts)).toLocaleString()
