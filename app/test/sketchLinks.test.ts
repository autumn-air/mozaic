// @vitest-environment jsdom
import { describe, expect, it } from "vitest"
import { clickedLink } from "../src/renderer/linkOpening.ts"
import { linkAllowed } from "../src/renderer/sketchLinks.ts"

const sketch = (why: string | null, pressed: boolean) => {
  const asked: string[] = []
  const shown: string[] = []
  return {
    asked,
    shown,
    ask: (type: string) => {
      asked.push(type)
      return Promise.resolve(why)
    },
    confirm: (_title: string, detail: string) => {
      shown.push(detail)
      return Promise.resolve(pressed)
    },
  }
}

describe("a link in an agent's sketch", () => {
  it("opens at once when the sketch says nothing untrusted was read", async () => {
    const { ask, confirm, shown } = sketch(null, false)
    expect(await linkAllowed("https://example.com", ask, confirm)).toBe(true)
    expect(shown).toEqual([])
  })

  it("asks first when it was, and opens only on Open", async () => {
    for (const pressed of [true, false]) {
      const { ask, confirm, shown } = sketch("Why.", pressed)
      expect(await linkAllowed("https://example.com/a?b=c", ask, confirm)).toBe(pressed)
      expect(shown).toEqual(["Why. It opens https://example.com/a?b=c"])
    }
  })

  it("isn't asked about when it isn't a web address", async () => {
    const { ask, confirm, asked } = sketch("Why.", false)
    expect(await linkAllowed("mailto:a@b.c", ask, confirm)).toBe(true)
    expect(asked).toEqual([])
  })

  it("is known by the sketch it sits in", () => {
    document.body.innerHTML =
      '<section data-panel="panel:s"><div data-gated-links="panel:s"><a id="in" href="https://a.test/">a</a></div></section><a id="out" href="https://b.test/">b</a>'
    const found = (id: string) => clickedLink(document.getElementById(id))
    expect(found("in")?.gate).toBe("panel:s")
    expect(found("out")?.gate).toBeNull()
  })
})
