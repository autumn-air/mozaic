// @vitest-environment jsdom
import { RegistryContext, useAtomValue } from "@effect/atom-react"
import { Effect } from "effect"
import { AtomRegistry } from "effect/reactivity"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it, vi } from "vitest"
import { scratchAtom } from "../src/renderer/atoms.ts"
import type { Connection } from "../src/renderer/connection.ts"
import { ScratchHost } from "../src/renderer/Scratch.tsx"
import { askSheet } from "../src/renderer/scratch.ts"
import { openSheet } from "../src/renderer/sheets.ts"

const REFUSED = "That terminal isn't open any more"
const roots: Root[] = []
Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

afterEach(() => {
  for (const root of roots.splice(0)) act(() => root.unmount())
  document.body.innerHTML = ""
})

const refusing = () => {
  const asked: string[] = []
  const replies: PromiseWithResolvers<string>[] = []
  const connection = {
    ask: (_stream: string, type: string) => {
      if (!type.endsWith("/ask")) return Effect.succeed('{"_tag":"ok","value":null}')
      return Effect.suspend(() => {
        asked.push(type)
        const reply = Promise.withResolvers<string>()
        replies.push(reply)
        return Effect.promise(() => reply.promise)
      })
    },
    send: vi.fn(),
    listen: () => () => {},
    watch: () => () => {},
  } as unknown as Connection
  const refuse = () => replies.at(-1)?.resolve(JSON.stringify({ _tag: "err", value: REFUSED }))
  return { asked, connection, refuse }
}

const Shown = ({ connection }: { connection: Connection }) => {
  useAtomValue(scratchAtom)
  return <ScratchHost connection={connection} onShowApp={() => {}} />
}

const settled = () => act(() => new Promise((resolve) => setTimeout(resolve, 0)))

const starting = () => document.body.querySelector("[aria-label='Starting…']")

describe("a question that can't start", () => {
  it("says why in the sheet that was already showing Starting…, and can be asked again", async () => {
    const { asked, connection, refuse } = refusing()
    const registry = AtomRegistry.make()
    const host = document.createElement("div")
    document.body.append(host)
    const root = createRoot(host)
    roots.push(root)
    act(() =>
      root.render(
        <RegistryContext.Provider value={registry}>
          <Shown connection={connection} />
        </RegistryContext.Provider>,
      ),
    )
    await act(async () => {
      void openSheet(connection, registry, "mozaic:ask-and-run", askSheet("why?", "/w"), false, "w")
    })
    await settled()
    expect(starting()).not.toBeNull()

    refuse()
    await settled()
    expect(document.body.querySelector(".kit-error-line")?.textContent).toBe(REFUSED)
    expect(starting()).toBeNull()

    const again = [...document.body.querySelectorAll("button")].find((button) => button.textContent === "Try again")
    await act(async () => again?.click())
    await settled()
    expect(asked).toHaveLength(2)
    expect(starting()).not.toBeNull()
  })
})
