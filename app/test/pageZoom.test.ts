import { describe, expect, it } from "vitest"
import { factorsFrom, pageZoom, type Storing, siteOf } from "../src/renderer/pageZoom.ts"

const storage = (): Storing & { held: string | null } => {
  const store = {
    held: null as string | null,
    getItem: () => store.held,
    setItem: (_: string, value: string) => {
      store.held = value
    },
  }
  return store
}

describe("a web page's text size", () => {
  it("is remembered for each site, so another page there starts the same", () => {
    const zoom = pageZoom(storage())
    zoom.remember("docs.example.com", 1.3)
    zoom.remember("other.example.com", 0.8)
    expect(zoom.recall("docs.example.com")).toBe(1.3)
    expect(zoom.recall("other.example.com")).toBe(0.8)
    expect(zoom.recall("new.example.com")).toBe(1)
  })

  it("forgets a site once it is back to 100%", () => {
    const held = storage()
    const zoom = pageZoom(held)
    zoom.remember("docs.example.com", 1.3)
    zoom.remember("docs.example.com", 1)
    expect(held.held).toBe("{}")
  })

  it("keeps a site's name from its address, for web pages only", () => {
    expect(siteOf("https://docs.example.com:8080/a?b=1")).toBe("docs.example.com:8080")
    expect(siteOf("about:blank")).toBeNull()
    expect(siteOf("not a url")).toBeNull()
  })

  it("ignores stored sizes that make no sense", () => {
    expect(factorsFrom('{"a.com":1.2,"b.com":9,"c.com":"big"}')).toEqual({ "a.com": 1.2 })
    expect(factorsFrom("nonsense")).toEqual({})
  })
})
