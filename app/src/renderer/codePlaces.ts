import type { CodePlace } from "../generated/mozaic_ui.ts"
import { tilde } from "./output.ts"

export type PlaceGroup = {
  readonly path: string
  readonly name: string
  readonly folder: string
  readonly places: readonly CodePlace[]
}

export type ShownLine = { readonly text: string; readonly from: number; readonly to: number }

const nameOf = (path: string) => path.slice(path.lastIndexOf("/") + 1)

const folderOf = (path: string) => path.slice(0, Math.max(path.lastIndexOf("/"), 0)) || "/"

export const placeOf = (path: string, home: string) => ({ name: nameOf(path), folder: tilde(folderOf(path), home) })

export const excerptLines = (code: string, first: number) => code.split("\n").map((_, at) => String(first + at))

export const placeGroups = (places: readonly CodePlace[], home: string): readonly PlaceGroup[] => {
  const byPath = new Map<string, CodePlace[]>()
  for (const place of places) byPath.set(place.path, [...(byPath.get(place.path) ?? []), place])
  return [...byPath].map(([path, held]) => ({ path, ...placeOf(path, home), places: held }))
}

export const shownLine = ({ text, column, end }: CodePlace): ShownLine => {
  const indent = text.length - text.trimStart().length
  const from = Math.max(column - 1 - indent, 0)
  return { text: text.slice(indent), from, to: Math.max(end - 1 - indent, from) }
}

export const markRange = (root: Element, from: number, to: number) => {
  if (to <= from) return
  const document = root.ownerDocument
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
  const texts: Text[] = []
  for (let node = walker.nextNode(); node; node = walker.nextNode()) texts.push(node as Text)
  let at = 0
  for (const text of texts) {
    const start = at
    at += text.length
    const first = Math.max(from, start)
    const last = Math.min(to, at)
    if (first >= last) continue
    const part = text.splitText(first - start)
    part.splitText(last - first)
    const mark = document.createElement("mark")
    mark.className = "code-place-word"
    part.replaceWith(mark)
    mark.append(part)
  }
}
