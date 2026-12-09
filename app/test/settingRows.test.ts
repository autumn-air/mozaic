import { describe, expect, it } from "vitest"
import {
  decodeShape,
  durationText,
  durationValue,
  extensionName,
  matching,
  rowsOf,
  sectionDocs,
  sectioned,
  shownText,
  spoken,
  typed,
  unset,
} from "../src/renderer/settingRows.ts"

const shape = decodeShape(
  JSON.stringify({
    kind: "group",
    doc: "Claude in your terminals.",
    fields: [
      {
        key: "codeColors",
        name: "code-colors",
        shape: {
          kind: "choice",
          doc: "How much color code gets.",
          options: [
            { value: "quiet", name: "quiet" },
            { value: "full", name: "full" },
          ],
        },
      },
      {
        key: "contextMeter",
        name: "context-meter",
        shape: {
          kind: "group",
          doc: "The meter in the session bar.",
          fields: [{ key: "bar", name: "bar", shape: { kind: "switch", doc: "A small bar." } }],
        },
      },
      {
        key: "announceAfter",
        name: "announce-after",
        shape: { kind: "number", whole: true, wide: false, unit: "seconds" },
      },
      { key: "model", name: "model", shape: { kind: "optional", of: { kind: "text" } } },
    ],
  }),
)

const defaults = { codeColors: "quiet", contextMeter: { bar: true }, announceAfter: 10, model: null }

describe("settings rows", () => {
  it("are one row per setting, sectioned by the group they sit in, marking what you changed", () => {
    const rows = rowsOf("mozaic:agent", shape, { ...defaults, contextMeter: { bar: false } }, defaults)
    expect(
      rows.map(({ key, section, label, doc, unit, changed }) => [key, section, label, doc, unit, changed]),
    ).toEqual([
      [["codeColors"], "", "Code colors", "How much color code gets.", null, false],
      [["contextMeter", "bar"], "Context meter", "Bar", "A small bar.", null, true],
      [["announceAfter"], "", "Announce after", "", "seconds", false],
      [["model"], "", "Model", "", null, false],
    ])
    const sections = sectioned(rows, sectionDocs(shape))
    expect(sections.map(({ title, doc, rows }) => [title, doc, rows.map(({ label }) => label)])).toEqual([
      ["", "", ["Code colors", "Announce after", "Model"]],
      ["Context meter", "The meter in the session bar.", ["Bar"]],
    ])
    expect(extensionName("mozaic:agent")).toBe("Agent")
  })

  it("are found by any words of their extension, section, label, or description", () => {
    const rows = rowsOf("mozaic:agent", shape, defaults, defaults)
    expect(matching(rows, "meter bar").map(({ label }) => label)).toEqual(["Bar"])
    expect(matching(rows, "color").map(({ label }) => label)).toEqual(["Code colors"])
    expect(matching(rows, "agent").length).toBe(4)
  })

  it("read and write times the way you'd say them", () => {
    expect(durationText(10, "seconds")).toBe("10s")
    expect(durationText(5400, "seconds")).toBe("1h 30m")
    expect(durationText(0, "seconds")).toBe("0s")
    expect(durationText(1500, "milliseconds")).toBe("1500ms")
    expect(durationText(2000, "milliseconds")).toBe("2s")
    expect(durationValue("1h 30m", "seconds")).toBe(5400)
    expect(durationValue("90", "seconds")).toBe(90)
    expect(durationValue("1.5s", "milliseconds")).toBe(1500)
    expect(() => durationValue("soon", "seconds")).toThrow("isn't a time")
    expect(shownText(120, "seconds")).toBe("2m")
  })

  it("call a table or list with nothing in it unset", () => {
    expect([{}, [], null, undefined].map(unset)).toEqual([true, true, true, true])
    expect([{ "mozaic:git": { fuel: 1 } }, ["a"], 0, false].map(unset)).toEqual([false, false, false, false])
  })

  it("turn what you type into the value the setting takes", () => {
    expect(typed({ kind: "number", whole: true, wide: true }, " 40 ")).toBe("40")
    expect(typed({ kind: "number", whole: false, wide: false }, "1.5")).toBe(1.5)
    expect(() => typed({ kind: "number", whole: true, wide: false }, "1.5")).toThrow("isn't a whole number")
    expect(typed({ kind: "number", whole: true, wide: false }, "2m", "seconds")).toBe(120)
    expect(typed({ kind: "optional", of: { kind: "text" } }, "  ")).toBeNull()
    expect(typed({ kind: "text" }, "opus")).toBe("opus")
  })
})

describe("a setting's name said in words", () => {
  it("capitalizes the first word and Mozaic wherever it stands", () => {
    expect(spoken("open-in-mozaic")).toBe("Open in Mozaic")
    expect(spoken("links-you-click")).toBe("Links you click")
  })
})
