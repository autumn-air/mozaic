import { highlightCode, tagHighlighter, tags } from "@lezer/highlight"
import type { DiffLine } from "./diff.ts"
import { type Parser, parameter, parserFor, requestLanguage } from "./languages.ts"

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

const sessionHtml = (code: string) => {
  const shell = parserFor("sh")
  return code
    .split("\n")
    .map((line) => {
      const prompt = PROMPT.exec(line)
      if (!prompt) return line === "" ? "" : `<span class="tok-output">${escaped(line)}</span>`
      const command = shell
        ? highlightedLines(line.slice(prompt[0].length), shell).join("\n")
        : escaped(line.slice(prompt[0].length))
      return `<span class="tok-prompt">${escaped(prompt[0])}</span>${command}`
    })
    .join("\n")
}

export const codeHtml = (code: string, fence: string | null) => {
  if (!fence) return escaped(code)
  if (isSession(fence, code)) return sessionHtml(code)
  const parser = parserFor(fence)
  if (!parser) requestLanguage(fence)
  return parser ? highlightedLines(code, parser).join("\n") : escaped(code)
}

export const highlightedHunk = (lines: readonly DiffLine[], parser: Parser) => {
  const html = new Map<DiffLine, string>()
  for (const keeps of [(line: DiffLine) => line.kind !== "add", (line: DiffLine) => line.kind !== "remove"]) {
    const side = lines.filter(keeps)
    const colored = highlightedLines(side.map((line) => line.text).join("\n"), parser)
    for (const [at, line] of side.entries()) html.set(line, colored[at] ?? escaped(line.text))
  }
  return html
}
