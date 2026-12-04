import type { Run } from "./frame.ts"

export type Point = { readonly line: number; readonly column: number }

export type Selection = { readonly anchor: Point; readonly focus: Point }

const graphemes = new Intl.Segmenter(undefined, { granularity: "grapheme" })
const boundary = /[\s"'`|;&()[\]{}<>]/u

export const ordered = ({ anchor, focus }: Selection): [Point, Point] =>
  anchor.line < focus.line || (anchor.line === focus.line && anchor.column <= focus.column)
    ? [anchor, focus]
    : [focus, anchor]

export const columnsOn = (selection: Selection, line: number, columns: number): [number, number] | undefined => {
  const [start, end] = ordered(selection)
  if (line < start.line || line > end.line) return undefined
  return [line === start.line ? start.column : 0, line === end.line ? end.column : columns - 1]
}

export const cellsOf = (runs: readonly Run[]): string[] =>
  runs.flatMap((run) => {
    const pieces = Array.from(graphemes.segment(run.text), ({ segment }) => segment)
    return Array.from({ length: run.cells }, (_, cell) => pieces[cell] ?? "")
  })

export const selectedText = (lines: readonly (readonly Run[])[], selection: Selection) => {
  const [start, end] = ordered(selection)
  const text: string[] = []
  for (let line = start.line; line <= end.line; line++) {
    const cells = cellsOf(lines[line] ?? [])
    const from = line === start.line ? start.column : 0
    const to = line === end.line ? end.column + 1 : cells.length
    text.push(cells.slice(from, to).join("").trimEnd())
  }
  return text.join("\n")
}

export const wordAt = (runs: readonly Run[], { line, column }: Point): Selection => {
  const cells = cellsOf(runs)
  const inWord = (at: number): boolean => {
    const cell = cells[at]
    return cell === "" ? at > 0 && inWord(at - 1) : cell !== undefined && !boundary.test(cell)
  }
  if (!inWord(column)) return { anchor: { line, column }, focus: { line, column } }
  let start = column
  let end = column
  while (start > 0 && inWord(start - 1)) start--
  while (end < cells.length - 1 && inWord(end + 1)) end++
  return { anchor: { line, column: start }, focus: { line, column: end } }
}

export const lineAt = (line: number, columns: number): Selection => ({
  anchor: { line, column: 0 },
  focus: { line, column: columns - 1 },
})
