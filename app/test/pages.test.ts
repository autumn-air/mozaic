import { describe, expect, it } from "vitest"
import type { Block, Pages } from "../src/generated/mozaic_ui.ts"
import { opened, pageSpans, pagesKey, placed, shownAfter, turned } from "../src/renderer/pages.ts"

const pages = (titles: readonly string[], start = 0): Pages => ({ titles: [...titles], start })
const text = (value: string): Block => ({ _tag: "text", value })

describe("pages", () => {
  it("take one block after them for each title, as many as there are", () => {
    const blocks = [text("before"), { _tag: "pages", ...pages(["Where", "When"]) } as Block, text("1"), text("2")]
    expect(pageSpans(pages(["Where", "When"]), blocks, 1)).toEqual([
      [2, 3],
      [3, 4],
    ])
    expect(pageSpans(pages(["Where", "When", "Why"]), blocks, 1)).toHaveLength(2)
    expect(pageSpans(pages(["Where"]), blocks, 3)).toEqual([])
  })

  it("take a card with the blocks it holds as one page", () => {
    const card = {
      _tag: "card",
      holds: 2,
      person: null,
      title: "Step 1",
      path: null,
      said: null,
      badges: [],
      label: null,
      color: null,
      actions: [],
      rail: false,
      priority: null,
    } as Block
    const blocks = [{ _tag: "pages", ...pages(["1", "2"]) } as Block, card, text("why"), text("code"), text("2")]
    expect(pageSpans(pages(["1", "2"]), blocks, 0)).toEqual([
      [1, 4],
      [4, 5],
    ])
  })

  it("take a group with the blocks it lays out as one page", () => {
    const group = { _tag: "group", holds: 2, arrangement: "row" } as Block
    const blocks = [{ _tag: "pages", ...pages(["1", "2"]) } as Block, group, text("a"), text("b"), text("2")]
    expect(pageSpans(pages(["1", "2"]), blocks, 0)).toEqual([
      [1, 4],
      [4, 5],
    ])
  })

  it("open at their start, kept to the pages there are", () => {
    expect(opened(pages(["a", "b", "c"], 1), 3)).toBe(1)
    expect(opened(pages(["a", "b", "c"], 7), 3)).toBe(2)
  })

  it("move back and forward without going past either end", () => {
    expect(turned(0, 1, 3)).toBe(1)
    expect(turned(2, 1, 3)).toBe(2)
    expect(turned(0, -1, 3)).toBe(0)
  })

  it("keep their key while text streams in before them and while questions are answered", () => {
    const block = { _tag: "pages", ...pages(["a", "b"]) } as Block
    const answered = { _tag: "pages", ...pages(["a", "b"], 1) } as Block
    const alone = [block, text("1"), text("2")]
    const after = [text("more"), text("streamed"), answered, text("1"), text("2")]
    expect(pagesKey(after, 2)).toBe(pagesKey(alone, 0))
  })

  it("key the pages blocks of one turn apart", () => {
    const block = { _tag: "pages", ...pages(["a"]) } as Block
    const blocks = [block, text("1"), block, text("2")]
    expect(pagesKey(blocks, 0)).not.toBe(pagesKey(blocks, 2))
  })

  it("stay on the page you turned to, until the first unanswered page moves", () => {
    expect(shownAfter(2, 0, pages(["a", "b", "c"], 0), 3)).toBe(2)
    expect(shownAfter(2, 0, pages(["a", "b", "c"], 1), 3)).toBe(1)
    expect(shownAfter(2, 0, pages(["a", "b"], 0), 2)).toBe(1)
  })

  it("say where you are among them", () => {
    expect(placed(0, 2)).toBe("1 of 2")
  })
})
