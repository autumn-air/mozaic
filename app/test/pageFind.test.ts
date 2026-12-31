import { describe, expect, it, vi } from "vitest"
import { pageKey } from "../src/main/pageKeys.ts"
import { type FoundInPage, type PageView, pageFinder } from "../src/renderer/pageFinder.ts"

const pressed = (key: string, held: Partial<Parameters<typeof pageKey>[0]> = {}) => ({
  type: "keyDown",
  key,
  meta: true,
  shift: false,
  alt: false,
  control: false,
  ...held,
})

describe("keys pressed in a page", () => {
  it("takes ⌘F, and ⌘G only while finding", () => {
    expect(pageKey(pressed("f"), false)).toBe("find")
    expect(pageKey(pressed("g"), false)).toBeNull()
    expect(pageKey(pressed("g"), true)).toBe("next")
    expect(pageKey(pressed("G", { shift: true }), true)).toBe("previous")
  })

  it("leaves the page everything else", () => {
    for (const input of [
      pressed("f", { meta: false }),
      pressed("f", { shift: true }),
      pressed("f", { alt: true }),
      pressed("f", { control: true }),
      pressed("f", { type: "keyUp" }),
      pressed("Escape", { meta: false }),
    ])
      expect(pageKey(input, true)).toBeNull()
  })
})

const fakePage = () => {
  let asked = 0
  let found: (event: FoundInPage) => void = () => {}
  const view = {
    findInPage: vi.fn(() => ++asked),
    stopFindInPage: vi.fn(),
    addEventListener: (_: "found-in-page", listener: (event: FoundInPage) => void) => {
      found = listener
    },
    removeEventListener: () => {},
    executeJavaScript: vi.fn(async () => "picked" as unknown),
    focus: vi.fn(),
  } satisfies PageView
  const answers = (requestId: number, matches: number, activeMatchOrdinal: number) =>
    found({ result: { requestId, matches, activeMatchOrdinal, finalUpdate: true } } as FoundInPage)
  return { view, answers }
}

describe("finding in a page", () => {
  const finding = () => {
    const { view, answers } = fakePage()
    const finder = pageFinder(view)
    const reported: unknown[] = []
    finder.reports?.((found) => reported.push(found))
    return { view, answers, finder, reported }
  }

  it("counts when the page answers, and only the latest question", () => {
    const { view, answers, finder, reported } = finding()
    expect(finder.find("one", false)).toBeNull()
    expect(finder.find("one", true)).toBeNull()
    answers(1, 9, 1)
    answers(2, 3, 1)
    expect(reported).toEqual([{ count: 3, at: 0 }])
    finder.step?.(-1)
    expect(view.findInPage).toHaveBeenLastCalledWith("one", { matchCase: true, forward: false, findNext: false })
    answers(3, 3, 3)
    expect(reported.at(-1)).toEqual({ count: 3, at: 2 })
  })

  it("has nothing for an empty question, and forgets when closed", () => {
    const { view, answers, finder, reported } = finding()
    expect(finder.find("", false)).toBe(0)
    expect(view.findInPage).not.toHaveBeenCalled()
    finder.find("one", false)
    finder.clear()
    answers(1, 2, 1)
    finder.step?.(1)
    expect(reported).toEqual([])
    expect(view.stopFindInPage).toHaveBeenCalledWith("clearSelection")
    expect(view.findInPage).toHaveBeenCalledTimes(1)
  })

  it("starts from what's selected in the page", async () => {
    await expect(finding().finder.selected()).resolves.toBe("picked")
  })
})
