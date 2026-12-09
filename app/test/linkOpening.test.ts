import { describe, expect, it } from "vitest"
import { linkChoice } from "../src/renderer/linkOpening.ts"

describe("where a clicked link opens", () => {
  it("follows the setting for web addresses", () => {
    expect(linkChoice("https://example.com/docs", "openInBrowser")).toBe("browser")
    expect(linkChoice("https://example.com/docs", "openInMozaic")).toBe("mozaic")
    expect(linkChoice("http://localhost:4201/finance", "ask")).toBe("ask")
  })

  it("leaves anything that isn't a web address to the browser path whatever the setting", () => {
    for (const url of ["file:///etc/hosts", "mailto:a@b.c", "javascript:alert(1)", "not a url"])
      expect(linkChoice(url, "openInMozaic")).toBe("browser")
  })
})
