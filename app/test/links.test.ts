import { describe, expect, it } from "vitest"
import { opensOutside } from "../src/main/links.ts"

describe("links in the window", () => {
  it("open web pages in the browser and nothing else", () => {
    expect(opensOutside("https://code.claude.com/docs")).toBe(true)
    expect(opensOutside("http://localhost:4201/finance")).toBe(true)
    expect(opensOutside("file:///etc/passwd")).toBe(false)
    expect(opensOutside("javascript:alert(1)")).toBe(false)
    expect(opensOutside("not a url")).toBe(false)
  })
})
