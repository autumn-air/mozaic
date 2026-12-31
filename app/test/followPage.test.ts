import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { follower, namer, remembered } from "../src/renderer/followPage.ts"

describe("an address worth remembering", () => {
  it("is http or https", () => {
    expect(remembered("http://localhost:4201/a?tab=2#/route")).toBe("http://localhost:4201/a?tab=2#/route")
    for (const address of ["about:blank", "file:///etc/hosts", "data:text/html,hi", "javascript:alert(1)", "nothing"])
      expect(remembered(address)).toBeNull()
  })

  it("has no user name or password", () => {
    expect(remembered("https://ada:hunter2@example.com/a")).toBe("https://example.com/a")
  })

  it("isn't one that carries a one-time token or a secret", () => {
    for (const address of [
      "https://example.com/callback?code=abc&state=xyz",
      "https://example.com/#access_token=abc&token_type=bearer",
      "https://example.com/#/reset?token=abc",
      "https://example.com/a?X-Amz-Signature=abc",
      "https://example.com/a?client%5Fsecret=abc",
      "https://example.com/a?api_key=abc",
      "https://example.com/a;jsessionid=1?SessionId=abc",
    ])
      expect(remembered(address), address).toBeNull()
  })

  it("isn't endless", () => {
    expect(remembered(`http://a/${"b".repeat(2_048)}`)).toBeNull()
  })
})

describe("following a page", () => {
  beforeEach(() => vi.useFakeTimers())
  afterEach(() => vi.useRealTimers())

  const followed = (from: string) => {
    const told: string[] = []
    let at = from
    const following = follower(
      from,
      () => at,
      (url) => told.push(url),
    )
    const goes = (url: string) => {
      at = url
      following.moved()
    }
    return { told, goes, following }
  }

  it("tells where the page settles, not every step", () => {
    const { told, goes } = followed("http://a/")
    for (let step = 0; step < 50; step++) goes(`http://a/?step=${step}`)
    expect(told).toEqual([])
    vi.advanceTimersByTime(1_000)
    expect(told).toEqual(["http://a/?step=49"])
  })

  it("keeps a page that never stops moving to one address every few seconds", () => {
    const { told, goes } = followed("http://a/")
    for (let tick = 0; tick < 200; tick++) {
      goes(`http://a/?tick=${tick}`)
      vi.advanceTimersByTime(100)
    }
    expect(told.length).toBe(4)
  })

  it("says nothing of a page it won't remember, or one it already told", () => {
    const { told, goes } = followed("http://a/")
    goes("http://a/?token=once")
    vi.advanceTimersByTime(1_000)
    goes("http://a/")
    vi.advanceTimersByTime(1_000)
    expect(told).toEqual([])
  })

  it("tells at once when the window is going, and nothing once stopped", () => {
    const { told, goes, following } = followed("http://a/")
    goes("http://a/one")
    following.flush()
    expect(told).toEqual(["http://a/one"])
    goes("http://a/two")
    following.stop()
    vi.advanceTimersByTime(60_000)
    expect(told).toEqual(["http://a/one"])
  })
})

describe("naming a page", () => {
  beforeEach(() => vi.useFakeTimers())
  afterEach(() => vi.useRealTimers())

  const named = () => {
    const told: string[] = []
    let at = "http://a/"
    const naming = namer(
      () => at,
      (title) => told.push(title),
    )
    return {
      told,
      naming,
      goes: (url: string) => {
        at = url
        naming.left()
      },
    }
  }

  it("tells the title a page settles on, not every frame of an animated one", () => {
    const { told, naming } = named()
    for (let tick = 0; tick < 200; tick++) {
      naming.titled(`(${tick}) Inbox`, true)
      vi.advanceTimersByTime(100)
    }
    expect(told.length).toBe(4)
  })

  it("says a loaded page with no title has none, and nothing before it has said", () => {
    const { told, naming, goes } = named()
    naming.titled("Cart", true)
    vi.advanceTimersByTime(1_000)
    goes("http://a/bare")
    naming.again()
    vi.advanceTimersByTime(60_000)
    expect(told).toEqual(["Cart"])
    naming.titled("a/bare", false)
    naming.loaded()
    vi.advanceTimersByTime(1_000)
    expect(told).toEqual(["Cart", ""])
  })

  it("says nothing for a page that isn't http or https", () => {
    const { told, naming, goes } = named()
    goes("about:blank")
    naming.loaded()
    vi.advanceTimersByTime(60_000)
    expect(told).toEqual([])
  })

  it("tells the same title again when asked, and keeps a huge one short", () => {
    const { told, naming } = named()
    naming.titled("x".repeat(10_000), true)
    vi.advanceTimersByTime(1_000)
    naming.again()
    vi.advanceTimersByTime(5_000)
    expect(told.map((title) => title.length)).toEqual([500, 500])
  })
})
