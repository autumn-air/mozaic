// @vitest-environment jsdom
import { RegistryContext } from "@effect/atom-react"
import { AtomRegistry } from "effect/reactivity"
import { act, createElement } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it } from "vitest"
import type { Block } from "../src/generated/mozaic_ui.ts"
import { Connection } from "../src/renderer/connection.ts"
import { KitBlocks } from "../src/renderer/KitBlocks.tsx"
import { MENUS } from "../src/renderer/kit/Menu.tsx"

const channels: MessageChannel[] = []
const roots: Root[] = []

afterEach(() => {
  for (const root of roots.splice(0)) act(() => root.unmount())
  for (const channel of channels.splice(0)) {
    channel.port1.close()
    channel.port2.close()
  }
})

const drawn = (blocks: readonly Block[]) => {
  const channel = new MessageChannel()
  channels.push(channel)
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  roots.push(root)
  const kit = createElement(KitBlocks, {
    connection: new Connection(channel.port1),
    stream: "app:mozaic:workspace/workspaces",
    pkg: "mozaic:workspace",
    blocks,
  })
  act(() => root.render(createElement(RegistryContext.Provider, { value: AtomRegistry.make() }, kit)))
  return host
}

const newWorkspace: Block = {
  _tag: "menu",
  text: "+",
  detail: "New workspace",
  tone: null,
  menu: [
    {
      label: "New workspace…",
      description: null,
      current: false,
      does: { _tag: "ask", request: "new-workspace", payload: "{}", field: "name", placeholder: "Name" },
      fold: null,
      shortcut: null,
    },
  ],
  more: null,
  popover: null,
  placing: null,
}

describe("a menu block", () => {
  it("sits in its app's flow while closed, not as an open menu's box", () => {
    const host = drawn([newWorkspace, { _tag: "text", value: "Acme" }])
    expect(host.textContent).toContain("New workspace")
    expect(host.querySelector(MENUS)).toBeNull()
  })
})
