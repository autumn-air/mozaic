import { describe, expect, it } from "vitest"
import { isOutside, leaves } from "../src/main/web.ts"

describe("where a web panel's page may go", () => {
  const page = "http://localhost:4201/finance"

  it("stays in the panel when only new windows go outside, sign-ins on other sites included", () => {
    expect(leaves("newWindows", page, "http://localhost:4201/finance/check-writing")).toBe(false)
    expect(leaves("newWindows", page, "https://login.example.com/authorize")).toBe(false)
  })

  it("sends other sites out when asked, by host and port", () => {
    expect(leaves("otherSites", page, "http://localhost:4201/finance/check-writing")).toBe(false)
    expect(leaves("otherSites", page, "http://localhost:4202/")).toBe(true)
    expect(leaves("otherSites", page, "https://login.example.com/authorize")).toBe(true)
    expect(leaves("otherSites", "", "https://login.example.com/authorize")).toBe(false)
  })

  it("never goes to anything but http and https", () => {
    expect(leaves("newWindows", page, "file:///etc/passwd")).toBe(true)
    expect(leaves("newWindows", page, "javascript:alert(1)")).toBe(true)
  })

  it("takes only the two rules from the window", () => {
    expect(isOutside("otherSites")).toBe(true)
    expect(isOutside("everything")).toBe(false)
  })
})
