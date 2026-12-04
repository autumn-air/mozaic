import { describe, expect, it } from "vitest"
import {
  commandKey,
  commandPayload,
  type Entry,
  grouped,
  helpItems,
  isCommandKey,
  matching,
  offeredCommands,
} from "../src/renderer/commands.ts"

const entry = (group: string, label: string, detail: string): Entry => ({
  key: `${group}/${label}`,
  group,
  label,
  detail,
  run: () => undefined,
})

const entries = [
  entry("New scratch", "Shell", "A throwaway shell in the current directory."),
  entry("Recent", "lsof -i :4201", "Shell"),
  entry("Workspaces", "Open Finance UI", ""),
  entry("Panels", "finance", "Terminal"),
]

describe("the palette", () => {
  it("finds entries by their label or detail, ignoring case", () => {
    expect(matching(entries, "SHELL").map(({ label }) => label)).toEqual(["Shell", "lsof -i :4201"])
    expect(matching(entries, "terminal").map(({ label }) => label)).toEqual(["finance"])
    expect(matching(entries, "  ")).toBe(entries)
  })

  it("keeps entries in order under their groups", () => {
    expect(grouped(matching(entries, "fin")).map(({ group, entries }) => [group, entries.length])).toEqual([
      ["Workspaces", 1],
      ["Panels", 1],
    ])
  })

  it("gathers a group's entries where it first appears, wherever they come from", () => {
    const gathered = grouped([...entries, entry("Workspaces", "New workspace", "")])
    expect(gathered.map(({ group }) => group)).toEqual(["New scratch", "Recent", "Workspaces", "Panels"])
    expect(gathered[2]?.entries.map(({ label }) => label)).toEqual(["Open Finance UI", "New workspace"])
  })
})

describe("extension commands", () => {
  const table = (fields: Record<string, unknown>) => ({
    pkg: "mozaic:workspace",
    table: JSON.stringify({
      id: "new-workspace",
      label: "New workspace",
      group: "Workspaces",
      detail: null,
      request: "new-workspace",
      payload: null,
      ask: null,
      choices: null,
      here: null,
      strm: null,
      ...fields,
    }),
  })

  it("come from each extension's [[command]] tables, leaving out any that don't read", () => {
    const offered = offeredCommands([table({}), { pkg: "me:broken", table: "{" }])
    expect(offered.map(({ pkg, command }) => [pkg, command.label])).toEqual([["mozaic:workspace", "New workspace"]])
  })

  it("send their payload with where you are when they ask for it and what you typed on top", () => {
    const [plain] = offeredCommands([table({ payload: '{"kind":"blank"}' })])
    const [placed] = offeredCommands([table({ here: true })])
    const here = '{"here":{"workspace":"main"}}'
    expect(plain && JSON.parse(commandPayload(plain.command, here, { name: "Away" }))).toEqual({
      kind: "blank",
      name: "Away",
    })
    expect(placed && JSON.parse(commandPayload(placed.command, here, { name: "Away" }))).toEqual({
      here: { workspace: "main" },
      name: "Away",
    })
  })

  it("that say help go in the Help menu, which runs them as the palette does", () => {
    const offered = offeredCommands([
      table({}),
      { ...table({ id: "send-feedback", label: "Send feedback…", help: true }), pkg: "mozaic:devtools" },
    ])
    expect(helpItems(offered)).toEqual([{ command: "command/mozaic:devtools/send-feedback", label: "Send feedback…" }])
    expect(isCommandKey(commandKey("mozaic:devtools", "send-feedback"))).toBe(true)
    expect(isCommandKey("new-workspace")).toBe(false)
  })
})
