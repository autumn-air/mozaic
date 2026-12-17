// @vitest-environment jsdom
import { describe, expect, it } from "vitest"
import type { Panel } from "../src/generated/mozaic_ui.ts"
import type { OfferedPanel } from "../src/renderer/atoms.ts"
import { commandKey, offeredCommands } from "../src/renderer/commands.ts"
import { availablePayload, commandRun, MOST_IDS, panelTitlesPayload } from "../src/renderer/usageNotes.ts"

const table = (pkg: string, id: string) => ({
  pkg,
  table: JSON.stringify({
    id,
    label: "A label the window shows",
    group: "Git",
    detail: "Some detail",
    request: "do-it",
    payload: '{"secret":"x"}',
    ask: null,
    choices: null,
    here: null,
    strm: null,
  }),
})

const panel = (pkg: string, kind: string): OfferedPanel => ({
  pkg,
  kind,
  panel: { title: "Titled" } as unknown as Panel,
})

describe("what the window tells Tune-ups", () => {
  it("is ids with their extension and nothing else, without repeats", () => {
    const commands = offeredCommands([table("mozaic:git", "switch-branch"), table("mozaic:git", "switch-branch")])
    const sent = JSON.parse(availablePayload(commands, [panel("mozaic:git", "mozaic:git/log")]))
    expect(sent).toEqual({
      commands: [{ pkg: "mozaic:git", id: "switch-branch" }],
      panels: [{ pkg: "mozaic:git", id: "mozaic:git/log" }],
    })
    expect(JSON.stringify(sent)).not.toContain("label")
    expect(JSON.stringify(sent)).not.toContain("secret")
  })

  it("is the same text for the same tables in any order, and at most 400 ids of each", () => {
    const ids = Array.from({ length: MOST_IDS + 50 }, (_, n) => table("mozaic:git", `c${n}`))
    const forward = availablePayload(offeredCommands(ids), [])
    expect(availablePayload(offeredCommands([...ids].reverse()), [])).toBe(forward)
    expect(JSON.parse(forward).commands).toHaveLength(MOST_IDS)
  })

  it("names a command you run by its extension and id, and nothing else you pick", () => {
    expect(commandRun(commandKey("mozaic:git", "switch-branch"))).toEqual({ pkg: "mozaic:git", id: "switch-branch" })
    expect(commandRun("choice/mozaic:git/switch-branch/0")).toBeNull()
    expect(commandRun("workspace/main")).toBeNull()
  })

  it("sends each panel kind with the title New panel shows and nothing else", () => {
    const sent = JSON.parse(
      panelTitlesPayload([panel("mozaic:git", "mozaic:git/changes"), panel("mozaic:file", "mozaic:file/file")]),
    )
    expect(sent).toEqual({
      titles: [
        { kind: "mozaic:file/file", title: "Titled" },
        { kind: "mozaic:git/changes", title: "Titled" },
      ],
    })
  })
})
