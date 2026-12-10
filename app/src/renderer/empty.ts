import type { EmptyState } from "../generated/mozaic_ui.ts"

const SENTENCE_END = /(?<=[.!?])\s+/

const withoutPeriod = (sentence: string) => sentence.replace(/\.$/, "")

export const emptyOf = (text: string): EmptyState => {
  const [first = "", ...rest] = text.trim().split(SENTENCE_END)
  const detail = rest.join(" ").trim()
  return { icon: null, title: withoutPeriod(first), detail: detail === "" ? null : detail, action: null }
}
