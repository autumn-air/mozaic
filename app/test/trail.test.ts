import { describe, expect, it } from "vitest"
import { goneBack, goneForward, MOST_STOPS, NO_TRAIL, replaced, travelKey } from "../src/renderer/trail.ts"

const a = { key: "/a.ts", line: null }
const b = { key: "/b.ts", line: 4 }
const c = { key: "/c.ts", line: 9 }

describe("a panel replaced in place", () => {
  it("goes back to what it showed, and forward again", () => {
    const trail = replaced(replaced(NO_TRAIL, a), b)
    const back = goneBack(trail, c)
    expect(back?.to).toEqual(b)
    const again = goneBack(back?.trail ?? NO_TRAIL, b)
    expect(again?.to).toEqual(a)
    const forward = goneForward(again?.trail ?? NO_TRAIL, a)
    expect(forward?.to).toEqual(b)
    expect(forward?.trail.back).toEqual([a])
  })

  it("has nowhere to go with no history", () => {
    expect(goneBack(NO_TRAIL, a)).toBeNull()
    expect(goneForward(NO_TRAIL, a)).toBeNull()
  })

  it("forgets what was ahead when it is replaced again after going back", () => {
    const back = goneBack(replaced(NO_TRAIL, a), b)
    expect(back?.trail.forward).toEqual([b])
    expect(replaced(back?.trail ?? NO_TRAIL, a).forward).toEqual([])
  })

  it("keeps only the latest stops", () => {
    let trail = NO_TRAIL
    for (let line = 0; line < MOST_STOPS + 5; line++) trail = replaced(trail, { key: "/a.ts", line })
    expect(trail.back).toHaveLength(MOST_STOPS)
    expect(trail.back.at(-1)?.line).toBe(MOST_STOPS + 4)
  })

  it("goes back on cmd-[ and forward on cmd-], and nothing else", () => {
    const keys = { metaKey: true, shiftKey: false, altKey: false, ctrlKey: false }
    expect(travelKey({ ...keys, key: "[" })).toBe("back")
    expect(travelKey({ ...keys, key: "]" })).toBe("forward")
    expect(travelKey({ ...keys, shiftKey: true, key: "[" })).toBeNull()
    expect(travelKey({ ...keys, metaKey: false, key: "[" })).toBeNull()
  })
})
