import { Schema } from "effect"
import type { CSSProperties } from "react"
import { OutputLine, type StyledRun } from "../generated/mozaic_terminal.ts"
import { color, type Palette } from "./palette.ts"

const decodeLine = Schema.decodeUnknownSync(OutputLine)

const renamedRun = (run: unknown) => {
  if (typeof run !== "object" || run === null || !("flags" in run)) return run
  const { flags, ...rest } = run
  return { ...rest, flgs: flags }
}

const pageLine = (text: string) => {
  const line: unknown = JSON.parse(text)
  if (typeof line !== "object" || line === null || !("runs" in line) || !Array.isArray(line.runs)) {
    return decodeLine(line)
  }
  return decodeLine({ ...line, runs: line.runs.map(renamedRun) })
}

export const readPage = (text: string): OutputLine[] =>
  text
    .split("\n")
    .filter((line) => line !== "")
    .map(pageLine)

const INVERSE = 1
const BOLD = 2
const ITALIC = 4
const UNDERLINE = 8
const DIM = 128
const HIDDEN = 256
const STRIKEOUT = 512
const FOREGROUND = 256
const BACKGROUND = 257

const plain = (run: StyledRun) => run.bg === BACKGROUND && (run.flgs & INVERSE) === 0

const trimEnd = (runs: StyledRun[]) => {
  const trimmed = [...runs]
  while (trimmed.length > 0) {
    const last = trimmed[trimmed.length - 1]
    if (!last || !plain(last)) break
    const text = last.text.trimEnd()
    if (text !== "") {
      trimmed[trimmed.length - 1] = { ...last, text }
      break
    }
    trimmed.pop()
  }
  return trimmed
}

export type Placed = StyledRun & { readonly column: number }

export type Line = { readonly at: number; readonly runs: readonly Placed[] }

export const placed = (runs: readonly StyledRun[]): Placed[] => {
  let column = 0
  return runs.map((run) => {
    const placed = { ...run, column }
    column += run.cells
    return placed
  })
}

export const logicalLines = (lines: readonly OutputLine[]): Line[] => {
  const joined: { at: number; runs: StyledRun[] }[] = []
  let continuing = false
  lines.forEach((line, at) => {
    const last = joined[joined.length - 1]
    if (continuing && last) last.runs.push(...line.runs)
    else joined.push({ at, runs: [...line.runs] })
    continuing = line.wrapped
  })
  return joined.map(({ at, runs }) => ({ at, runs: placed(trimEnd(runs)) }))
}

const LONG_OUTPUT = 20
const LAST_LINE_SHOWN = 80

const textOf = (line: Line) => line.runs.map((run) => run.text).join("")

const shortened = (text: string) => (text.length > LAST_LINE_SHOWN ? `${text.slice(0, LAST_LINE_SHOWN - 1)}…` : text)

export const outputSummary = (pages: readonly (readonly OutputLine[] | null)[]): string | null => {
  const lines = logicalLines(pages.flatMap((page) => page ?? []))
  if (lines.length <= LONG_OUTPUT) return null
  const last = lines.findLast((line) => textOf(line).trim() !== "")
  return `${lines.length} lines${last ? ` · the last: ${shortened(textOf(last).trim())}` : ""}`
}

export const runStyle = (palette: Palette, run: StyledRun): CSSProperties => {
  const inverse = (run.flgs & INVERSE) !== 0
  const fg = inverse ? run.bg : run.fg
  const bg = inverse ? run.fg : run.bg
  const decorations = [run.flgs & UNDERLINE && "underline", run.flgs & STRIKEOUT && "line-through"].filter(Boolean)
  return {
    color: inverse || fg !== FOREGROUND ? color(palette, fg) : undefined,
    background: inverse || bg !== BACKGROUND ? color(palette, bg) : undefined,
    fontWeight: run.flgs & BOLD ? 600 : undefined,
    fontStyle: run.flgs & ITALIC ? "italic" : undefined,
    textDecoration: decorations.length > 0 ? decorations.join(" ") : undefined,
    opacity: run.flgs & DIM ? 0.6 : undefined,
    visibility: run.flgs & HIDDEN ? "hidden" : undefined,
  }
}

export const duration = (ms: number) => {
  if (ms < 1000) return `${ms} ms`
  if (ms < 60_000) return `${(ms / 1000).toFixed(1)} s`
  return `${Math.floor(ms / 60_000)}m ${Math.round((ms % 60_000) / 1000)}s`
}

export const tilde = (path: string, home: string) =>
  home !== "" && (path === home || path.startsWith(`${home}/`)) ? `~${path.slice(home.length)}` : path

export type Status = { tone: "ok" | "warn" | "bad" | "muted"; label: string }

export const stamped = (at: number, now: Date) => {
  const started = new Date(at)
  const time = started.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" })
  if (started.toDateString() === now.toDateString()) return time
  return `${started.toLocaleDateString([], { month: "short", day: "numeric" })}, ${time}`
}
