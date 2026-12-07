import DOMPurify from "dompurify"
import { Marked } from "marked"
import type { CodeColors } from "../generated/mozaic_canvas.ts"
import { detected, diffLanguage, lastPath } from "./detection.ts"
import { isUrl, looksLikePath } from "./files.ts"
import { codeHtml, diffParts, escaped, isDiff } from "./highlighting.ts"

const fenceOf = (lang: string | undefined) => (lang ?? "").split(/\s/)[0] ?? ""

const marked = (language: string | null, colors: CodeColors, brackets: boolean) => {
  let near: string | null = null
  return new Marked({
    async: false,
    walkTokens(token) {
      if (token.type === "paragraph" || token.type === "heading") near = lastPath(token.text) ?? near
      if (token.type !== "code" || colors === "plain" || fenceOf(token.lang) !== "") return
      const found = detected(token.text, { path: near, turn: language }, colors === "full")
      if (found) token.lang = found.fence
    },
    renderer: {
      code({ text, lang }) {
        const parts = diffParts(lang)
        const fence = colors === "plain" ? null : parts.fence
        const inner = isDiff(fence) ? (parts.inner ?? diffLanguage(text, colors === "full") ?? language) : null
        return `<pre><code>${codeHtml(text, fence, inner, brackets)}</code></pre>`
      },
      codespan({ text }) {
        if (looksLikePath(text) && !isUrl(text)) return `<code class="path">${escaped(text)}</code>`
        return `<code>${colors === "full" && language ? codeHtml(text, language, null, brackets) : escaped(text)}</code>`
      },
    },
  })
}

export const sanitized = (html: string) => DOMPurify.sanitize(html, { RETURN_DOM_FRAGMENT: true })

export const codeFragment = (text: string, language: string | null, inner: string | null = null, brackets = false) =>
  sanitized(codeHtml(text, language, inner, brackets))

export const markdown = (text: string, language: string | null = null, colors: CodeColors = "full", brackets = false) =>
  sanitized(marked(language, colors, brackets).parse(text) as string)
