import { Schema } from "effect"
import { type Block, Content, type IncludedOn } from "../generated/mozaic_ui.ts"
import type { Watched } from "./connection.ts"

export type IncludeShown = { readonly blocks: readonly Block[] } | { readonly unanswered: string }

const decodeContent = Schema.decodeUnknownSync(Content)

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" && value !== null && !Array.isArray(value)

const isEmpty = (value: unknown) => isRecord(value) && Object.keys(value).length === 0

const isBlock = (value: unknown) => isRecord(value) && typeof value._tag === "string"

const cell = (value: unknown): string => {
  if (value === null || value === undefined) return ""
  return typeof value === "string" ? value : typeof value === "object" ? JSON.stringify(value) : String(value)
}

const isAcronym = (word: string) => word.length > 1 && word === word.toUpperCase()

const wordOf = (word: string, first: boolean) => {
  if (isAcronym(word)) return word
  const lower = word.toLowerCase()
  return first ? lower.charAt(0).toUpperCase() + lower.slice(1) : lower
}

export const asWords = (name: string) =>
  name
    .replace(/([a-z0-9])([A-Z])/g, "$1 $2")
    .split(/[-_\s]+/)
    .filter((word) => word !== "")
    .map((word, at) => wordOf(word, at === 0))
    .join(" ")

const columnsOf = (records: readonly unknown[]): readonly string[] => {
  const columns: string[] = []
  for (const record of records) {
    const keys = isRecord(record) ? Object.keys(record) : ["value"]
    for (const [at, key] of keys.entries()) {
      if (columns.includes(key)) continue
      const next = keys.slice(at + 1).find((later) => columns.includes(later))
      columns.splice(next === undefined ? columns.length : columns.indexOf(next), 0, key)
    }
  }
  return columns
}

const tableOf = (records: readonly unknown[]): Block => {
  const keys = columnsOf(records)
  return {
    _tag: "table",
    columns: keys.map(asWords),
    rows: records.map((record) => keys.map((key) => cell(isRecord(record) ? record[key] : record))),
    cells: null,
    sortable: null,
    sorted: null,
    selectable: null,
  }
}

const NO_FACT = { tone: null, quoted: null, detail: null, was: null, change: null, aside: null }

const factsOf = (record: Record<string, unknown>): Block => ({
  _tag: "facts",
  title: "",
  rows: null,
  facts: Object.entries(record).map(([key, value]) => ({ ...NO_FACT, label: asWords(key), value: cell(value) })),
})

const unwrapped = (value: unknown): IncludeShown | unknown => {
  if (!isRecord(value) || Object.keys(value).length !== 2) return value
  if (value._tag === "ok") return value.value
  if (value._tag === "err") return { unanswered: cell(value.value) }
  return value
}

const drawn = (value: unknown): IncludeShown => {
  if (value === null || value === undefined || isEmpty(value)) return { blocks: [] }
  if (Array.isArray(value)) {
    if (value.every(isEmpty)) return { blocks: [] }
    if (!value.every(isBlock)) return { blocks: [tableOf(value)] }
    try {
      return { blocks: decodeContent(value) }
    } catch (error) {
      return { unanswered: `Mozaic can't draw those blocks: ${error instanceof Error ? error.message : error}` }
    }
  }
  if (isRecord(value)) return { blocks: [factsOf(value)] }
  return { blocks: [{ _tag: "caption", value: cell(value) }] }
}

export const shownInclude = (watched: Watched): IncludeShown => {
  if (watched._tag !== "answer") return { unanswered: watched.reason }
  let value: unknown
  try {
    value = JSON.parse(watched.answer)
  } catch {
    return { unanswered: "The answer isn't JSON Mozaic can read." }
  }
  const opened = unwrapped(value)
  if (isRecord(opened) && typeof opened.unanswered === "string" && Object.keys(opened).length === 1)
    return { unanswered: opened.unanswered }
  return drawn(opened)
}

export const queryParts = (query: string) => {
  const at = query.lastIndexOf("/")
  return at > 0 && at < query.length - 1 ? { pkg: query.slice(0, at), name: query.slice(at + 1) } : null
}

export const includeStream = (on: IncludedOn | null | undefined, own: string, terminal: string | null) => {
  if (on == null || on._tag === "panel") return own
  return on._tag === "beside" ? terminal : on.value
}

const joined = (reason: string) =>
  reason
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => line !== "")
    .join(" ")

export const included = {
  loading: "Loading…",
  nothing: (query: string) => `${query} has nothing to show.`,
  failed: (query: string, reason: string) => `Can't show ${query}: ${joined(reason)}`,
  noTerminal: (query: string) => `Can't show ${query}: no terminal is beside this panel.`,
  tooDeep: (query: string) => `Can't show ${query}: includes are nested too deeply.`,
}

export const MOST_NESTED = 3
