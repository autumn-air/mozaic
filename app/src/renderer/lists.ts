import { EditorSelection, type EditorState, type StateCommand } from "@codemirror/state"
import type { KeyBinding } from "@codemirror/view"

const ITEM = /^(\s*)([-*+]|\d{1,9}[.)])([ \t]+)(\[[ xX]\][ \t]+)?/
const NUMBERED = /^(\d+)([.)])$/
const SPACES = /^[ \t]*/

type Item = {
  readonly indent: string
  readonly marker: string
  readonly gap: string
  readonly box: boolean
  readonly prefix: number
}

export const listItem = (line: string): Item | null => {
  const found = ITEM.exec(line)
  if (found === null) return null
  const [prefix, indent = "", marker = "", gap = "", box] = found
  return { indent, marker, gap, box: box !== undefined, prefix: prefix.length }
}

const counted = (marker: string) => {
  const numbered = NUMBERED.exec(marker)
  return numbered === null ? marker : `${Number(numbered[1]) + 1}${numbered[2]}`
}

export const nextItem = ({ indent, marker, gap, box }: Item) => `${indent}${counted(marker)}${gap}${box ? "[ ] " : ""}`

const itemAtCursor = (state: EditorState) => {
  const { main } = state.selection
  if (state.selection.ranges.length !== 1 || !main.empty) return null
  const line = state.doc.lineAt(main.head)
  const item = listItem(line.text)
  const column = main.head - line.from
  if (item === null || column < item.prefix) return null
  return { line, item, column }
}

export const continueList: StateCommand = ({ state, dispatch }) => {
  const at = itemAtCursor(state)
  if (at === null) return false
  const { line, item, column } = at
  const indented = line.from + item.indent.length
  if (line.text.slice(item.prefix).trim() === "") {
    dispatch(
      state.update({
        changes: { from: indented, to: line.to },
        selection: EditorSelection.cursor(indented),
        scrollIntoView: true,
        userEvent: "delete",
      }),
    )
    return true
  }
  const from = line.from + column
  const spaces = SPACES.exec(line.text.slice(column))?.[0].length ?? 0
  const insert = `\n${nextItem(item)}`
  dispatch(
    state.update({
      changes: { from, to: from + spaces, insert },
      selection: EditorSelection.cursor(from + insert.length),
      scrollIntoView: true,
      userEvent: "input",
    }),
  )
  return true
}

export const deleteListMarker: StateCommand = ({ state, dispatch }) => {
  const at = itemAtCursor(state)
  if (at === null || at.column !== at.item.prefix) return false
  const from = at.line.from + at.item.indent.length
  dispatch(
    state.update({
      changes: { from, to: at.line.from + at.column },
      selection: EditorSelection.cursor(from),
      userEvent: "delete.backward",
    }),
  )
  return true
}

export const listKeymap: readonly KeyBinding[] = [
  { key: "Enter", run: continueList },
  { key: "Backspace", run: deleteListMarker },
]
