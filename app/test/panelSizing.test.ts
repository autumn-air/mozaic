import { describe, expect, it } from "vitest"
import {
  fileContent,
  fittingFor,
  kindTextsOf,
  newPanelSize,
  rememberedSize,
  type SizeSettings,
  SMALLEST_NEW,
  sizedFor,
  sizeKindOf,
  sizesOf,
  sketchContent,
  terminalContent,
  textScope,
} from "../src/renderer/panelSizing.ts"

const MOST = { w: 720, h: 460 }

describe("a new panel's size", () => {
  it("is exactly the width and height given when fixed, whatever its content", () => {
    expect(sizedFor("fixed", MOST, { w: 400, h: 300 })).toEqual(MOST)
    expect(sizedFor("fixed", MOST, undefined)).toEqual(MOST)
  })

  it("takes the size its content needs when that is under the most", () => {
    expect(sizedFor("fitToContent", MOST, { w: 500, h: 300 })).toEqual({ w: 500, h: 300 })
  })

  it("stops at the width and height given when its content needs more", () => {
    expect(sizedFor("fitToContent", MOST, { w: 2000, h: 5000 })).toEqual(MOST)
    expect(sizedFor("fitToContent", MOST, { w: 500, h: 5000 })).toEqual({ w: 500, h: 460 })
  })

  it("never opens smaller than the least, and never past a most that is smaller still", () => {
    expect(sizedFor("fitToContent", MOST, { w: 40, h: 30 })).toEqual(SMALLEST_NEW)
    expect(sizedFor("fitToContent", { w: 300, h: 150 }, { w: 40, h: 30 })).toEqual({ w: 300, h: 150 })
  })

  it("takes the most when it can't tell what its content needs", () => {
    expect(sizedFor("fitToContent", MOST, undefined)).toEqual(MOST)
  })
})

describe("what a panel's content needs", () => {
  it("grows a file with its lines and its longest line, up to 120 letters wide", () => {
    const short = fileContent("one\ntwo\n")
    const long = fileContent(`${"a".repeat(500)}\n${"line\n".repeat(99)}`)
    expect(fileContent("one\ntwo").h).toBe(short.h)
    expect(long.h).toBeGreaterThan(short.h)
    expect(long.w).toBe(fileContent("a".repeat(120)).w)
    expect(short.w).toBeLessThan(long.w)
  })

  it("grows a sketch with its blocks", () => {
    expect(sketchContent(10).h).toBeGreaterThan(sketchContent(2).h)
  })

  it("gives a terminal room for a usable screen", () => {
    expect(terminalContent().h).toBeGreaterThanOrEqual(480)
  })
})

const STARTING = { opens: "fixed", width: 720, height: 460, text: 100 } as const

const settings = (
  changes: Partial<SizeSettings["panelSizes"]> = {},
  legacy: Partial<SizeSettings> = {},
): SizeSettings => ({
  panelSizing: "fixed",
  panelWidth: 720,
  panelHeight: 460,
  textSize: 100,
  panelSizes: {
    terminal: STARTING,
    file: STARTING,
    sketch: STARTING,
    webPage: STARTING,
    claude: STARTING,
    apps: STARTING,
    ...changes,
  },
  ...legacy,
})

describe("a panel's kind for sizing", () => {
  it("names terminals, files, sketches, web pages, and Claude's panels, and takes every other panel as an app", () => {
    expect(sizeKindOf("mozaic:terminal")).toBe("terminal")
    expect(sizeKindOf("mozaic:file")).toBe("file")
    expect(sizeKindOf("mozaic:sketch")).toBe("sketch")
    expect(sizeKindOf("mozaic:web")).toBe("webPage")
    expect(sizeKindOf("mozaic:agent/send-to")).toBe("claude")
    expect(sizeKindOf("mozaic:git")).toBe("apps")
    expect(sizeKindOf("acme:thing/panel")).toBe("apps")
  })
})

describe("how each kind of new panel is sized", () => {
  it("is today's New panel size for every kind until a kind's own row changes", () => {
    const sizes = sizesOf(settings({}, { panelSizing: "fitToContent", panelWidth: 900, panelHeight: 600 }))
    expect(fittingFor(sizes, "mozaic:file")).toEqual({ sizing: "fitToContent", most: { w: 900, h: 600 } })
    expect(fittingFor(sizes, "mozaic:git")).toEqual({ sizing: "fitToContent", most: { w: 900, h: 600 } })
  })

  it("takes a changed row for its kind alone", () => {
    const sizes = sizesOf(settings({ file: { opens: "fitToContent", width: 760, height: 900, text: 100 } }))
    expect(fittingFor(sizes, "mozaic:file")).toEqual({ sizing: "fitToContent", most: { w: 760, h: 900 } })
    expect(fittingFor(sizes, "mozaic:terminal")).toEqual({ sizing: "fixed", most: { w: 720, h: 460 } })
  })

  it("holds a row you saved at exactly the starting numbers", () => {
    const sizes = sizesOf(
      settings({ file: { ...STARTING, chosen: true } }, { panelSizing: "fitToContent", panelWidth: 900 }),
    )
    expect(fittingFor(sizes, "mozaic:file")).toEqual({ sizing: "fixed", most: { w: 720, h: 460 } })
    expect(fittingFor(sizes, "mozaic:terminal")).toEqual({ sizing: "fitToContent", most: { w: 900, h: 460 } })
  })

  it("is the starting size when settings haven't arrived", () => {
    expect(fittingFor(sizesOf(undefined), "mozaic:web")).toEqual({ sizing: "fixed", most: { w: 720, h: 460 } })
  })
})

describe("a remembered size", () => {
  const sizes = [{ kind: "mozaic:file", key: "/a.rs", width: 900, height: 700 }]

  it("belongs to the same kind showing the same thing", () => {
    expect(rememberedSize(sizes, "mozaic:file", "/a.rs")).toEqual({ w: 900, h: 700 })
    expect(rememberedSize(sizes, "mozaic:sketch", "/a.rs")).toBeUndefined()
    expect(rememberedSize(sizes, "mozaic:file", "/b.rs")).toBeUndefined()
  })

  it("is none for a panel that shows nothing in particular", () => {
    expect(rememberedSize(sizes, "mozaic:file", null)).toBeUndefined()
    expect(rememberedSize(sizes, "mozaic:terminal", undefined)).toBeUndefined()
  })
})

describe("where a new panel is sized from", () => {
  const sizes = sizesOf(
    settings({
      terminal: { opens: "fixed", width: 900, height: 500, text: 100 },
      apps: { opens: "fixed", width: 400, height: 300, text: 100 },
    }),
  )

  it("is its own kind's size, not the apps size", () => {
    expect(newPanelSize(sizes, [], "mozaic:terminal", null)).toEqual({ w: 900, h: 500 })
    expect(newPanelSize(sizes, [], "mozaic:git", null)).toEqual({ w: 400, h: 300 })
  })

  it("is the remembered size when there is one", () => {
    const remembered = [{ kind: "mozaic:terminal", key: "zsh", width: 1000, height: 640 }]
    expect(newPanelSize(sizes, remembered, "mozaic:terminal", "zsh")).toEqual({ w: 1000, h: 640 })
    expect(newPanelSize(sizes, remembered, "mozaic:terminal", null)).toEqual({ w: 900, h: 500 })
  })
})

describe("a kind's text size", () => {
  it("is a share of the usual size for each kind, 100% until it is changed", () => {
    const texts = kindTextsOf(settings({ file: { ...STARTING, text: 120 } }))
    expect(texts.file).toBe(1.2)
    expect(texts.terminal).toBe(1)
    expect(kindTextsOf(undefined).apps).toBe(1)
  })
})

describe("where a panel's text size is kept", () => {
  it("is the same for the same file reopened, so it comes back at its text size", () => {
    const closed = textScope("panel:old", "mozaic:file", "/a.rs")
    const reopened = textScope("panel:new", "mozaic:file", "/a.rs")
    const kept = new Map([[closed, 1.3]])
    expect(kept.get(reopened)).toBe(1.3)
  })

  it("is different for another file, another kind, and a panel that shows nothing in particular", () => {
    expect(textScope("panel:1", "mozaic:file", "/b.rs")).not.toBe(textScope("panel:1", "mozaic:file", "/a.rs"))
    expect(textScope("panel:1", "mozaic:sketch", "/a.rs")).not.toBe(textScope("panel:1", "mozaic:file", "/a.rs"))
    expect(textScope("panel:1", "mozaic:terminal", undefined)).toBe("panel:1")
  })
})
