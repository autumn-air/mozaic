// @vitest-environment jsdom
import { Effect } from "effect"
import { AtomRegistry } from "effect/reactivity"
import { describe, expect, it, vi } from "vitest"
import { scratchAtom } from "../src/renderer/atoms.ts"
import type { Connection } from "../src/renderer/connection.ts"
import { askSheet } from "../src/renderer/scratch.ts"
import { dismissWhenStarted, openSheet } from "../src/renderer/sheets.ts"

const answering = () => {
  const asked: string[] = []
  const reply = Promise.withResolvers<string>()
  const connection = {
    ask: (_stream: string, type: string, payload: string) =>
      Effect.suspend(() => {
        asked.push(`${type} ${payload}`)
        return type.endsWith("/ask")
          ? Effect.promise(() => reply.promise)
          : Effect.succeed('{"_tag":"ok","value":null}')
      }),
    send: vi.fn(),
  } as unknown as Connection
  const started = () => reply.resolve('{"_tag":"ok","value":"terminal:1"}')
  return { asked, connection, started }
}

describe("a sheet dismissed while it's still starting", () => {
  it("is dismissed once it has a panel, and doesn't come back", async () => {
    const { asked, connection, started } = answering()
    const registry = AtomRegistry.make()
    registry.mount(scratchAtom)
    const opening = openSheet(connection, registry, "mozaic:ask-and-run", askSheet("why?", "/w"), false, "w")
    const shown = registry.get(scratchAtom)
    if (shown?.stage !== "sheet") throw new Error("no sheet")
    dismissWhenStarted(shown)
    registry.set(scratchAtom, null)
    started()
    await opening
    expect(registry.get(scratchAtom)).toBeNull()
    expect(asked.at(-1)).toBe('mozaic:ask-and-run/dismiss-scratch {"panel":"terminal:1"}')
  })
})
