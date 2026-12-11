import { describe, expect, it } from "vitest"
import { askedAbout, extensionOf, extensionOfFront, extensionOfPanel } from "../src/renderer/askedAbout.ts"

describe("the extension a question is about", () => {
  it("is the name after the package's prefix, for a package or a panel kind", () => {
    expect(extensionOf("mozaic:terminal")).toBe("terminal")
    expect(extensionOf("mozaic:ask-and-run/ask")).toBe("ask-and-run")
    expect(extensionOf(null)).toBeNull()
    expect(extensionOf("")).toBeNull()
  })

  it("is the one that drew what you right-clicked, else the one the panel is of", () => {
    const nearby = new Map([["p1", "mozaic:git/changes"]])
    expect(extensionOfPanel({ panel: "p1", about: "mozaic:terminal" }, nearby)).toBe("terminal")
    expect(extensionOfPanel({ panel: "p1", about: null }, nearby)).toBe("git")
    expect(extensionOfPanel({ panel: "p9", about: null }, nearby)).toBeNull()
  })

  it("is the one of the panel in front, or none when nothing is", () => {
    const panels = [
      { panel: "a", kind: "mozaic:git/changes" },
      { panel: "b", kind: "mozaic:terminal/terminal" },
    ]
    expect(extensionOfFront(panels, ["b"])).toBe("terminal")
    expect(extensionOfFront(panels, [])).toBeNull()
  })

  it("names the extension where the text says to, and says nothing of it when none is known", () => {
    expect(askedAbout("What should change{ in extension}?", "terminal")).toBe("What should change in terminal?")
    expect(askedAbout("What should change{ in extension}?", null)).toBe("What should change?")
    expect(askedAbout("Ask Claude about this", "terminal")).toBe("Ask Claude about this")
  })
})
