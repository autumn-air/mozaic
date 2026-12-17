import type { Block, Pages } from "../generated/mozaic_ui.ts"
import { heldBy } from "./cards.ts"

const clamped = (at: number, count: number) => Math.min(count - 1, Math.max(0, at))

export type Span = readonly [from: number, to: number]

export const pageSpans = (pages: Pages, blocks: readonly Block[], at: number): readonly Span[] => {
  const spans: Span[] = []
  let next = at + 1
  while (spans.length < pages.titles.length && next < blocks.length) {
    const block = blocks[next] as Block
    const to = next + 1 + heldBy(block, blocks, next)
    spans.push([next, to])
    next = to
  }
  return spans
}

export const pagesKey = (blocks: readonly Block[], at: number) =>
  `pages:${blocks.slice(0, at).filter((block) => block._tag === "pages").length}`

export const shownAfter = (shown: number, seen: number, pages: Pages, count: number) =>
  pages.start === seen ? clamped(shown, count) : opened(pages, count)

export const opened = (pages: Pages, count: number) => clamped(pages.start, count)

export const turned = (shown: number, by: 1 | -1, count: number) => clamped(shown + by, count)

export const placed = (shown: number, count: number) => `${shown + 1} of ${count}`
