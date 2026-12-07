import { highlightCode, tagHighlighter, tags } from "@lezer/highlight"
import type { DiffLine } from "./diff.ts"
import { canColor, grammarFor, type Parser, parameter, parserFor, requestLanguage } from "./languages.ts"
import { grammarReady, type Run, runsOf } from "./textmate.ts"

export const escaped = (text: string) => text.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`)

export const mozaicHighlighter = tagHighlighter([
  { tag: tags.keyword, class: "tok-keyword" },
  { tag: tags.self, class: "tok-self" },
  { tag: [tags.typeName, tags.className], class: "tok-type" },
  { tag: tags.namespace, class: "tok-namespace" },
  { tag: [tags.function(tags.variableName), tags.function(tags.propertyName)], class: "tok-function" },
  { tag: tags.function(tags.definition(tags.variableName)), class: "tok-function" },
  { tag: tags.macroName, class: "tok-macro" },
  { tag: [tags.propertyName, tags.definition(tags.propertyName)], class: "tok-property" },
  { tag: tags.attributeName, class: "tok-attribute" },
  { tag: parameter, class: "tok-parameter" },
  { tag: tags.definition(tags.variableName), class: "tok-definition" },
  { tag: [tags.special(tags.variableName), tags.standard(tags.variableName)], class: "tok-builtin" },
  { tag: tags.variableName, class: "tok-variable" },
  { tag: [tags.string, tags.character, tags.docString], class: "tok-string" },
  { tag: [tags.special(tags.string), tags.regexp, tags.escape], class: "tok-escape" },
  { tag: tags.number, class: "tok-number" },
  { tag: [tags.bool, tags.null, tags.atom, tags.unit, tags.constant(tags.variableName)], class: "tok-constant" },
  { tag: tags.comment, class: "tok-comment" },
  { tag: tags.operator, class: "tok-operator" },
  { tag: tags.punctuation, class: "tok-punctuation" },
  { tag: [tags.meta, tags.annotation, tags.documentMeta, tags.labelName], class: "tok-meta" },
  { tag: [tags.processingInstruction, tags.list, tags.contentSeparator], class: "tok-mark" },
  { tag: tags.tagName, class: "tok-tag" },
  { tag: tags.heading, class: "tok-heading" },
  { tag: [tags.link, tags.url], class: "tok-link" },
  { tag: tags.emphasis, class: "tok-emphasis" },
  { tag: tags.strong, class: "tok-strong" },
  { tag: tags.monospace, class: "tok-code" },
  { tag: tags.quote, class: "tok-quote" },
  { tag: tags.inserted, class: "tok-inserted" },
  { tag: tags.deleted, class: "tok-deleted" },
  { tag: tags.changed, class: "tok-changed" },
])

const PROMPT = /^(\$|❯) /
const SHELLS = new Set(["sh", "bash", "zsh", "shell", "console", "sh-session", "shellsession", "terminal"])

export const startsWithPrompt = (text: string) => PROMPT.test(text.trimStart())

export const isSession = (fence: string, text: string) => SHELLS.has(fence.toLowerCase()) && startsWithPrompt(text)

const span = (text: string, classes: string) =>
  classes ? `<span class="${classes}">${escaped(text)}</span>` : escaped(text)

export const highlightedLines = (code: string, parser: Parser): string[] => {
  const lines = [""]
  highlightCode(
    code,
    parser.parse(code),
    mozaicHighlighter,
    (text, classes) => {
      lines[lines.length - 1] += span(text, classes)
    },
    () => {
      lines.push("")
    },
  )
  return lines
}

type Colorer = (code: string) => string[]

const runHtml = ({ text, role }: Run) => span(text, role ? `tok-${role}` : "")

const textmateColorer =
  (id: string): Colorer =>
  (code) =>
    (runsOf(code, id) ?? []).map((runs) => runs.map(runHtml).join(""))

const lezerColorer =
  (parser: Parser): Colorer =>
  (code) =>
    highlightedLines(code, parser)

const colorer = (language: string): Colorer | null => {
  const id = grammarFor(language)
  if (id) {
    if (grammarReady(id)) return textmateColorer(id)
    requestLanguage(language)
    return null
  }
  const parser = parserFor(language)
  if (!parser) requestLanguage(language)
  return parser ? lezerColorer(parser) : null
}

export const coloredLines = (code: string, language: string): string[] | null => colorer(language)?.(code) ?? null

const colored = (code: string, language: string) => coloredLines(code, language)?.join("\n") ?? null

const sessionHtml = (code: string) =>
  code
    .split("\n")
    .map((line) => {
      const prompt = PROMPT.exec(line)
      if (!prompt) return line === "" ? "" : `<span class="tok-output">${escaped(line)}</span>`
      const command = line.slice(prompt[0].length)
      return `<span class="tok-prompt">${escaped(prompt[0])}</span>${colored(command, "sh") ?? escaped(command)}`
    })
    .join("\n")

const DIFFS = new Set(["diff", "patch"])
const DIFF_HEADER = /^(diff --git |index |--- |\+\+\+ |new file|deleted file|@@)/
const DIFF_MARKS: Record<DiffLine["kind"], string> = { context: " ", add: "+", remove: "-" }

type DiffRow = { readonly header: string } | { readonly line: DiffLine }

const diffRow = (line: string): DiffRow => {
  if (DIFF_HEADER.test(line)) return { header: line }
  const kind = line.startsWith("+") ? "add" : line.startsWith("-") ? "remove" : "context"
  const text = kind === "context" && !line.startsWith(" ") ? line : line.slice(1)
  return { line: { kind, old: null, new: null, text } }
}

const diffHtml = (code: string, inner: Colorer) => {
  const rows = code.split("\n").map(diffRow)
  const shown = coloredSides(
    rows.flatMap((row) => ("line" in row ? [row.line] : [])),
    inner,
  )
  return rows
    .map((row) =>
      "header" in row
        ? span(row.header, "tok-meta")
        : `<span class="code-diff ${row.line.kind}">${span(DIFF_MARKS[row.line.kind], "code-diff-mark")}${shown.get(row.line) ?? escaped(row.line.text)}</span>`,
    )
    .join("\n")
}

const innerColorer = (inner: string | null) => (inner ? colorer(inner) : null)

export const isDiff = (fence: string | null) => fence !== null && DIFFS.has(fence.toLowerCase())

export const diffParts = (language: string | null | undefined) => {
  const [first, second] = (language ?? "").trim().split(/\s+/)
  const fence = first ? first : null
  return { fence, inner: isDiff(fence) && second ? second : null }
}

const drawn = (code: string, fence: string, inner: string | null) => {
  const within = isDiff(fence) ? innerColorer(inner) : null
  if (within) return diffHtml(code, within)
  if (isSession(fence, code)) return sessionHtml(code)
  return colored(code, fence) ?? escaped(code)
}

const finished = (fence: string, inner: string | null, code: string) =>
  canColor(isDiff(fence) ? (inner ?? fence) : isSession(fence, code) ? "sh" : fence)

const REMEMBERED = 300
const remembered = new Map<string, string>()

export const codeHtml = (code: string, fence: string | null, inner: string | null = null) => {
  if (!fence) return escaped(code)
  const key = `${fence}\0${inner ?? ""}\0${code}`
  const known = remembered.get(key)
  if (known !== undefined) return known
  const html = drawn(code, fence, inner)
  if (finished(fence, inner, code)) {
    if (remembered.size >= REMEMBERED) remembered.delete(remembered.keys().next().value as string)
    remembered.set(key, html)
  }
  return html
}

const coloredSides = (lines: readonly DiffLine[], color: Colorer) => {
  const html = new Map<DiffLine, string>()
  for (const keeps of [(line: DiffLine) => line.kind !== "add", (line: DiffLine) => line.kind !== "remove"]) {
    const side = lines.filter(keeps)
    const shown = color(side.map((line) => line.text).join("\n"))
    for (const [at, line] of side.entries()) html.set(line, shown[at] ?? escaped(line.text))
  }
  return html
}

export const highlightedHunk = (lines: readonly DiffLine[], language: string) => {
  const color = colorer(language)
  return color ? coloredSides(lines, color) : null
}
