// @vitest-environment jsdom
import { Schema } from "effect"
import { afterEach, describe, expect, it } from "vitest"
import { Layout } from "../src/generated/mozaic_ui.ts"
import { Connection } from "../src/renderer/connection.ts"
import {
  ADD_PANEL,
  CLOSE_WORKSPACE,
  COLOR_GROUP,
  CREATE_WORKSPACE,
  MAKE_GROUP,
  OPEN_WORKSPACE,
  REMOVE_PANEL,
} from "../src/renderer/hosts.ts"
import { type MovingGroup, moveGroupToNewWorkspace } from "../src/renderer/moveGroup.ts"

type Asked = { readonly strm: string; readonly typ: string; readonly payload: unknown }

const channels: MessageChannel[] = []

const daemon = (refuses: (asked: Asked) => string | undefined = () => undefined) => {
  const channel = new MessageChannel()
  channels.push(channel)
  const asked: Asked[] = []
  const replies: Record<string, unknown> = { [CREATE_WORKSPACE]: "new-ws", [MAKE_GROUP]: "group:new" }
  channel.port2.onmessage = ({ data }) => {
    const { id, strm, typ, payload } = JSON.parse(data)
    const request = { strm, typ, payload: JSON.parse(payload) }
    asked.push(request)
    const no = refuses(request)
    const reply = no
      ? { _tag: "err", value: no }
      : { _tag: "ok", value: replies[typ] === undefined ? null : replies[typ] }
    channel.port2.postMessage(JSON.stringify({ _tag: "replied", id, reply: JSON.stringify(reply) }))
  }
  return { connection: new Connection(channel.port1), asked }
}

afterEach(() => {
  for (const channel of channels.splice(0)) {
    channel.port1.close()
    channel.port2.close()
  }
})

const layout = Schema.decodeUnknownSync(Layout)({
  arrangement: "arrangement",
  place: "place",
  placeAll: "place-all",
  camera: "camera",
  tabs: "tabs",
  view: "view",
  collapseGroup: "collapse-group",
  collapsePanel: "collapse-panel",
  sections: "sections",
})

const laying = (connection: Connection) => ({ connection, layout: { pkg: "mozaic:canvas", value: layout } })

const group: MovingGroup = {
  from: "main",
  name: "Servers",
  color: "peach",
  panels: [
    { panel: "terminal:1", kind: "mozaic:terminal" },
    { panel: "terminal:2", kind: "mozaic:terminal" },
  ],
  camera: { x: 20, y: 30, zoom: 60 },
  rects: new Map([
    ["terminal:1", { x: 100, y: 50, w: 600, h: 400 }],
    ["terminal:2", { x: 740, y: 50, w: 600, h: 400 }],
  ]),
}

const types = (asked: readonly Asked[]) => asked.map(({ typ }) => typ)

describe("moving a group to a new workspace", () => {
  it("makes the workspace, adds every panel and the group, then takes the panels out and opens it", async () => {
    const { connection, asked } = daemon()
    const made = await moveGroupToNewWorkspace(laying(connection), group)
    expect(made).toBe("new-ws")
    expect(asked.map(({ typ, payload }) => [typ, payload])).toEqual([
      [CREATE_WORKSPACE, { name: "Servers", glyph: null, color: "peach" }],
      [
        "mozaic:canvas/place-all",
        {
          panels: [
            { panel: "terminal:1", x: 100, y: 50, w: 600, h: 400 },
            { panel: "terminal:2", x: 740, y: 50, w: 600, h: 400 },
          ],
        },
      ],
      [ADD_PANEL, { workspace: "new-ws", panel: "terminal:1", kind: "mozaic:terminal" }],
      [ADD_PANEL, { workspace: "new-ws", panel: "terminal:2", kind: "mozaic:terminal" }],
      [MAKE_GROUP, { workspace: "new-ws", panels: ["terminal:1", "terminal:2"], name: "Servers" }],
      [COLOR_GROUP, { workspace: "new-ws", group: "group:new", color: "peach" }],
      ["mozaic:canvas/camera", { x: 20, y: 30, zoom: 60 }],
      [REMOVE_PANEL, { workspace: "main", panel: "terminal:1" }],
      [REMOVE_PANEL, { workspace: "main", panel: "terminal:2" }],
      [OPEN_WORKSPACE, { workspace: "new-ws" }],
    ])
  })

  it("never removes a panel from the old workspace before all of them are in the new one", async () => {
    const { connection, asked } = daemon()
    await moveGroupToNewWorkspace(laying(connection), group)
    const last = types(asked).lastIndexOf(ADD_PANEL)
    expect(types(asked).indexOf(REMOVE_PANEL)).toBeGreaterThan(last)
  })

  it("leaves everything where it was when a panel can't be added, and says so", async () => {
    const { connection, asked } = daemon(({ typ, payload }) =>
      typ === ADD_PANEL && (payload as { panel: string }).panel === "terminal:2" ? "No room" : undefined,
    )
    await expect(moveGroupToNewWorkspace(laying(connection), group)).rejects.toThrow(
      "Couldn't move Servers to a new workspace, and nothing moved: No room",
    )
    expect(
      asked.filter(
        ({ typ, payload }) => typ === REMOVE_PANEL && (payload as { workspace: string }).workspace === "main",
      ),
    ).toEqual([])
    expect(types(asked).slice(-2)).toEqual([REMOVE_PANEL, CLOSE_WORKSPACE])
    expect(types(asked)).not.toContain(OPEN_WORKSPACE)
  })

  it("still opens the new workspace and says so when a panel can't leave the old one", async () => {
    const { connection, asked } = daemon(({ typ, payload }) =>
      typ === REMOVE_PANEL && (payload as { panel: string }).panel === "terminal:1" ? "Gone already" : undefined,
    )
    await expect(moveGroupToNewWorkspace(laying(connection), group)).rejects.toThrow(
      "Moved Servers to a new workspace, but 1 panel also stays in the old one: Gone already",
    )
    expect(types(asked).at(-1)).toBe(OPEN_WORKSPACE)
  })
})
