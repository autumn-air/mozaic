import { Effect } from "effect"
import { describe, expect, it } from "vitest"
import type { Connection } from "../src/renderer/connection.ts"
import { languageHelp, spotAt } from "../src/renderer/languageHelp.ts"
import { type Item, withLanguage } from "../src/renderer/textMenu.ts"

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

  const labels = (items: readonly Item[]) =>
    items.map((item) => (item.kind === "separator" ? "-" : item.kind === "action" ? item.label : item.kind))

  it("ends with Go to definition after a rule, which runs what it was given", () => {
    let ran = 0
    const items = withLanguage([cut], { define: () => ran++, references: null })
    expect(labels(items)).toEqual(["edit", "-", "Go to definition"])
    const last = items.at(-1)
    if (last?.kind === "action") last.run()
    expect(ran).toBe(1)
  })

  it("has Find references after Go to definition when the server finds them", () => {
    const asked: string[] = []
    const items = withLanguage([cut], { define: () => asked.push("define"), references: () => asked.push("find") })
    expect(labels(items)).toEqual(["edit", "-", "Go to definition", "Find references"])
    const last = items.at(-1)
    if (last?.kind === "action") last.run()
    expect(asked).toEqual(["find"])
  })

  it("is left as it was when nothing can be defined or found there", () => {
    expect(withLanguage([cut], { define: null, references: null })).toEqual([cut])
  })
})

const answering = (replies: Readonly<Record<string, unknown>>, asked: string[]) =>
  ({
    ask: (stream: string, typ: string, payload: string) => {
      asked.push(`${stream} ${typ} ${payload}`)
      return Effect.succeed(JSON.stringify({ _tag: "ok", value: replies[typ] ?? null }))
    },
  }) as unknown as Connection

describe("finding references", () => {
  const found = { word: "greet", places: [{ path: "/w/a.ts", line: 3, column: 1, end: 6, text: "greet()" }], total: 1 }

  it("is offered only when a marker names a request for it", () => {
    expect(languageHelp(answering({}, []), "/w/a.ts", [], [], [])).toBeNull()
    const hovers = [{ pkg: "me:lsp", request: "hover" }]
    expect(languageHelp(answering({}, []), "/w/a.ts", hovers, [], [])?.references).toBeNull()
  })

  it("asks the first server that answers, with the spot, and names the panel to show them in", async () => {
    const asked: string[] = []
    const offered = [
      { pkg: "me:quiet", request: "uses", panel: "uses" },
      { pkg: "me:lsp", request: "references", panel: "references" },
    ]
    const help = languageHelp(answering({ "me:lsp/references": found }, asked), "/w/a.ts", [], [], offered)
    expect(await help?.references?.({ line: 3, column: 2 })).toEqual({ references: found, kind: "me:lsp/references" })
    expect(asked).toEqual([
      'me:quiet me:quiet/uses {"path":"/w/a.ts","line":3,"column":2}',
      'me:lsp me:lsp/references {"path":"/w/a.ts","line":3,"column":2}',
    ])
  })

  it("answers nothing when no server finds a place", async () => {
    const offered = [{ pkg: "me:lsp", request: "references", panel: "references" }]
    const help = languageHelp(
      answering({ "me:lsp/references": { ...found, places: [], total: 0 } }, []),
      "/w/a.ts",
      [],
      [],
      offered,
    )
    expect(await help?.references?.({ line: 3, column: 2 })).toBeNull()
  })
})
