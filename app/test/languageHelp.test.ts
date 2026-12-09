import { describe, expect, it } from "vitest"
import { spotAt } from "../src/renderer/languageHelp.ts"
import { type Item, withDefinition } from "../src/renderer/textMenu.ts"

const doc = {
  lineAt: (at: number) => (at < 10 ? { number: 1, from: 0 } : { number: 2, from: 10 }),
}

describe("where the pointer is in a file", () => {
  it("is a line and a column, both from 1, counted from the start of the line", () => {
    expect(spotAt(doc, 0)).toEqual({ line: 1, column: 1 })
    expect(spotAt(doc, 4)).toEqual({ line: 1, column: 5 })
    expect(spotAt(doc, 13)).toEqual({ line: 2, column: 4 })
  })
})

describe("the right-click menu of an editor with a language server", () => {
  const cut: Item = { kind: "edit", edit: "cut", label: "Cut", keys: "⌘X", enabled: false }

  it("ends with Go to definition after a rule, which runs what it was given", () => {
    let ran = 0
    const items = withDefinition([cut], () => ran++)
    expect(
      items.map((item) => (item.kind === "separator" ? "-" : item.kind === "action" ? item.label : item.kind)),
    ).toEqual(["edit", "-", "Go to definition"])
    const last = items.at(-1)
    if (last?.kind === "action") last.run()
    expect(ran).toBe(1)
  })

  it("is left as it was when nothing can be defined there", () => {
    expect(withDefinition([cut], null)).toEqual([cut])
  })
})
