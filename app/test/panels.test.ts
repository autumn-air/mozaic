// @vitest-environment jsdom
import { Schema } from "effect"
import { afterEach, describe, expect, it } from "vitest"
import { type Arrangement, Layout, Panel } from "../src/generated/mozaic_ui.ts"
import type { Workspace } from "../src/generated/mozaic_workspace.ts"
import { overlap } from "../src/renderer/canvas.ts"
import { Connection } from "../src/renderer/connection.ts"
import { inView } from "../src/renderer/excerpt.ts"
import {
  ADD_PANEL,
  JOIN_GROUP,
  LINK_PANEL,
  MAKE_GROUP,
  NOTE_OPENED,
  OPEN_WORKSPACE,
  RENAME_GROUP,
} from "../src/renderer/hosts.ts"
import { SIZE_KINDS, sizesOf } from "../src/renderer/panelSizing.ts"
import { adoptPanel, type Placing, placeBehind, placeWanted, type WantedPanel } from "../src/renderer/panels.ts"
import { overPeek } from "../src/renderer/peek.ts"

type Asked = { readonly strm: string; readonly typ: string; readonly payload: unknown }

const channels: MessageChannel[] = []

const daemon = (replies: Record<string, string> = {}) => {
  const channel = new MessageChannel()
  channels.push(channel)
  const asked: Asked[] = []
  channel.port2.onmessage = ({ data }) => {
    const { id, strm, typ, payload } = JSON.parse(data)
    asked.push({ strm, typ, payload: JSON.parse(payload) })
    const value = JSON.stringify(replies[typ] ?? null)
    channel.port2.postMessage(JSON.stringify({ _tag: "replied", id, reply: `{"_tag":"ok","value":${value}}` }))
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

const offered = (kind: string, more: Record<string, string> = {}) =>
  [kind, { pkg: kind, kind, panel: Schema.decodeUnknownSync(Panel)({ title: kind, query: "body", ...more }) }] as const

const WEB = offered("mozaic:web", { open: "open" })[1]

const FILE = offered("mozaic:file", { open: "open-path", key: "path", preview: "previewing", keep: "keep" })[1]

const placing = (connection: Connection, previewing: readonly string[] = []): Placing => ({
  laying: { connection, layout: { pkg: "mozaic:canvas", value: layout } },
  offered: new Map([offered("mozaic:terminal", { folder: "folder" }), offered("mozaic:web", { open: "open" })]),
  keys: new Map(),
  links: [],
  remembered: [],
  sizes: sizesOf({
    panelSizing: "fixed",
    panelWidth: 400,
    panelHeight: 300,
    textSize: 100,
    panelSizes: Object.fromEntries(
      SIZE_KINDS.map((kind) => [kind, { opens: "fixed", width: 720, height: 460, text: 100 }]),
    ) as never,
  }),
  spreads: new Map(),
  now: () => 0,
  titleOf: (panel) => panel,
  previewing: new Set(previewing),
})

const forms: Workspace = {
  workspace: "forms",
  name: "forms",
  glyph: "◆",
  color: "peach",
  panels: [{ panel: "terminal:2", kind: "mozaic:terminal" }],
  groups: [],
  folders: [],
}

const laid = (tabs: Arrangement["tabs"]): Arrangement => ({
  panels: [{ panel: "terminal:2", x: 100, y: 50, w: 600, h: 400 }],
  camera: null,
  tabs,
  collapsed: [],
  view: "canvas",
  collapsedPanels: [],
  sections: null,
})

const page: WantedPanel = {
  kind: "mozaic:web",
  args: '{"url":"http://localhost:4201/"}',
  key: null,
  beside: "terminal:2",
  line: null,
  second: false,
  claude: false,
}

describe("a panel wanted beside one in a workspace behind the one in front", () => {
  it("is placed in that workspace beside it and linked to it, and nothing opens that workspace", async () => {
    const { connection, asked } = daemon()
    const tabs = { open: [], active: null, tiling: "one" } as const
    const panel = await placeBehind(placing(connection), forms, laid(tabs), WEB, page)
    expect(asked).toEqual([
      { strm: panel, typ: "mozaic:web/open", payload: { url: "http://localhost:4201/" } },
      { strm: "forms", typ: "mozaic:canvas/place", payload: { panel, x: 740, y: 50, w: 400, h: 300 } },
      { strm: "mozaic:workspace", typ: ADD_PANEL, payload: { workspace: "forms", panel, kind: "mozaic:web" } },
      { strm: "mozaic:workspace", typ: LINK_PANEL, payload: { panel, terminal: "terminal:2" } },
    ])
    expect(asked.map(({ typ }) => typ)).not.toContain(OPEN_WORKSPACE)
  })

  it("opens as that workspace's tab when it shows tabs, so it's in view when you go there", async () => {
    const { connection, asked } = daemon()
    const tabs = { open: ["terminal:2"], active: "terminal:2", tiling: "one" } as const
    const panel = await placeBehind(placing(connection), forms, laid(tabs), WEB, page)
    expect(asked.at(-1)).toEqual({
      strm: "forms",
      typ: "mozaic:canvas/tabs",
      payload: { open: ["terminal:2", panel], active: panel, tiling: "one" },
    })
    expect(asked.map(({ typ }) => typ)).not.toContain(OPEN_WORKSPACE)
  })
})

describe("a panel wanted beside a sketch, which has a folder but is not a terminal", () => {
  const sketched = (links: Placing["links"]): Placing => {
    const base = placing(daemon().connection)
    return { ...base, offered: new Map([...base.offered, offered("mozaic:sketch", { folder: "folder" })]), links }
  }
  const beside: WantedPanel = { ...page, kind: "mozaic:web", beside: "sketch:1" }
  const workspace: Workspace = {
    ...forms,
    panels: [...forms.panels, { panel: "sketch:1", kind: "mozaic:sketch" }],
  }

  it("is never linked to the sketch as if the sketch were a terminal", async () => {
    const { connection, asked } = daemon()
    await placeWanted({ ...sketched([]), laying: placing(connection).laying }, into(workspace, NO_TABS), WEB, beside)
    expect(asked.map(({ typ }) => typ)).not.toContain(LINK_PANEL)
  })

  it("is linked to the terminal the sketch is linked to", async () => {
    const { connection, asked } = daemon()
    const links = [{ panel: "sketch:1", terminal: "terminal:2" }]
    await placeWanted({ ...sketched(links), laying: placing(connection).laying }, into(workspace, NO_TABS), WEB, beside)
    expect(asked.find(({ typ }) => typ === LINK_PANEL)?.payload).toMatchObject({ terminal: "terminal:2" })
  })
})

const claude: WantedPanel = { ...page, claude: true }

const grouped = (panels: readonly string[]): Workspace => ({
  ...forms,
  groups: [{ group: "g0", name: "Release 1", color: "teal", panels }],
})

const into = (workspace: Workspace, tabs: Arrangement["tabs"]) => ({
  workspace,
  placed: laid(tabs).panels,
  tabs,
})

const NO_TABS = { open: [], active: null, tiling: "one" } as const

const placedRects = (asked: readonly Asked[]) =>
  asked
    .filter(({ typ }) => typ === "mozaic:canvas/place")
    .map(({ payload }) => payload as { x: number; y: number; w: number; h: number })

describe("a Show me answer opened beside the focused terminal", () => {
  it("is placed next to it, without linking to it, forming a group or telling its agent", async () => {
    const { connection, asked } = daemon()
    const answer: WantedPanel = { ...page, claude: false, nearby: true }
    const panel = await placeWanted(placing(connection), into(forms, NO_TABS), WEB, answer)
    const types = asked.map(({ typ }) => typ)
    expect(placedRects(asked)).toEqual([{ panel, x: 740, y: 50, w: 400, h: 300 }])
    expect(asked.find(({ typ }) => typ === ADD_PANEL)?.payload).toMatchObject({ panel })
    for (const not of [LINK_PANEL, MAKE_GROUP, NOTE_OPENED]) expect(types).not.toContain(not)
  })
})

describe("a panel Claude opens beside a terminal", () => {
  it("forms a group named after the terminal with it when it has none, and tells the terminal's agent", async () => {
    const { connection, asked } = daemon({ [MAKE_GROUP]: "g1" })
    const panel = await placeWanted(placing(connection), into(forms, NO_TABS), WEB, claude)
    expect(asked.map(({ typ, payload }) => [typ, payload])).toEqual([
      ["mozaic:web/open", { url: "http://localhost:4201/" }],
      ["mozaic:canvas/place", { panel, x: 740, y: 50, w: 400, h: 300 }],
      [ADD_PANEL, { workspace: "forms", panel, kind: "mozaic:web" }],
      [LINK_PANEL, { panel, terminal: "terminal:2" }],
      [MAKE_GROUP, { workspace: "forms", panels: ["terminal:2", panel], name: null }],
      [RENAME_GROUP, { workspace: "forms", group: "g1", name: "terminal:2" }],
      [NOTE_OPENED, { panel }],
    ])
    expect(asked.at(-1)?.strm).toBe("terminal:2")
  })

  it("joins the terminal's group when it has one, without forming another", async () => {
    const { connection, asked } = daemon()
    const panel = await placeWanted(placing(connection), into(grouped(["terminal:2"]), NO_TABS), WEB, claude)
    const types = asked.map(({ typ }) => typ)
    expect(types).not.toContain(MAKE_GROUP)
    expect(asked.find(({ typ }) => typ === JOIN_GROUP)?.payload).toEqual({
      workspace: "forms",
      group: "g0",
      panels: [panel],
    })
  })

  it("never becomes the active tab, in the workspace in front or one behind it", async () => {
    const { connection, asked } = daemon()
    const tabs = { open: ["terminal:2"], active: "terminal:2", tiling: "one" } as const
    await placeWanted(placing(connection), into(forms, tabs), WEB, claude)
    await placeBehind(placing(connection), forms, laid(tabs), WEB, claude)
    expect(asked.map(({ typ }) => typ)).not.toContain("mozaic:canvas/tabs")
  })

  it("opens beside a terminal in the nearest clear spot, never on another panel", async () => {
    const { connection, asked } = daemon()
    const taken = { panel: "terminal:3", x: 740, y: 50, w: 400, h: 300 }
    const workspace = { ...forms, panels: [...forms.panels, { panel: "terminal:3", kind: "mozaic:terminal" }] }
    await placeWanted(
      placing(connection),
      { workspace, placed: [...laid(NO_TABS).panels, taken], tabs: NO_TABS },
      WEB,
      claude,
    )
    const [spot] = placedRects(asked)
    expect(spot).toMatchObject({ x: 100, y: 490, w: 400, h: 300 })
  })

  it("spread several opened together in a grid two across, in one group, without covering each other", async () => {
    const { connection, asked } = daemon({ [MAKE_GROUP]: "g1" })
    const together = placing(connection)
    const into_ = into(forms, NO_TABS)
    const panels = await Promise.all(
      [1, 2, 3, 4].map((each) =>
        placeWanted(together, into_, WEB, { ...claude, args: `{"url":"http://localhost:4201/${each}"}` }),
      ),
    )
    const rects = placedRects(asked)
    expect(rects.map(({ x, y }) => [x, y])).toEqual([
      [740, 50],
      [1180, 50],
      [740, 390],
      [1180, 390],
    ])
    for (const [at, rect] of rects.entries()) {
      for (const other of rects.slice(at + 1)) expect(overlap(rect, other)).toBe(0)
    }
    const types = asked.map(({ typ }) => typ)
    expect(types.filter((typ) => typ === MAKE_GROUP)).toHaveLength(1)
    expect(asked.filter(({ typ }) => typ === JOIN_GROUP).map(({ payload }) => payload)).toEqual(
      panels.slice(1).map((panel) => ({ workspace: "forms", group: "g1", panels: [panel] })),
    )
    expect(types.filter((typ) => typ === NOTE_OPENED)).toHaveLength(4)
  })

  it("starts a new grid once ten seconds have passed since the last", async () => {
    const { connection, asked } = daemon({ [MAKE_GROUP]: "g1" })
    let now = 0
    const later = { ...placing(connection), now: () => now }
    await placeWanted(later, into(forms, NO_TABS), WEB, claude)
    now = 10_001
    await placeWanted(later, into(forms, NO_TABS), WEB, claude)
    expect(placedRects(asked).map(({ x, y }) => [x, y])).toEqual([
      [740, 50],
      [740, 50],
    ])
  })

  it("doesn't group or tell anyone when you open the panel yourself", async () => {
    const { connection, asked } = daemon()
    await placeWanted(placing(connection), into(forms, NO_TABS), WEB, { ...claude, claude: false })
    const types = asked.map(({ typ }) => typ)
    for (const typ of [MAKE_GROUP, JOIN_GROUP, NOTE_OPENED]) expect(types).not.toContain(typ)
  })
})

describe("a panel opened while looking at part of the canvas", () => {
  const seeing = (camera: { x: number; y: number }, w = 1000, h = 900) => ({
    camera: { ...camera, zoom: 1 },
    viewport: { w, h },
  })
  const wholly = (rect: { x: number; y: number; w: number; h: number }, view: ReturnType<typeof seeing>) =>
    rect.x >= -view.camera.x &&
    rect.y >= -view.camera.y &&
    rect.x + rect.w <= -view.camera.x + view.viewport.w &&
    rect.y + rect.h <= -view.camera.y + view.viewport.h

  it("goes below its terminal when the spot to the right would be out of view", async () => {
    const { connection, asked } = daemon({ [MAKE_GROUP]: "g1" })
    const view = seeing({ x: 0, y: 0 })
    await placeWanted({ ...placing(connection), seeing: () => view }, into(forms, NO_TABS), WEB, claude)
    expect(placedRects(asked)).toEqual([expect.objectContaining({ x: 100, y: 490, w: 400, h: 300 })])
  })

  it("goes into the view when its terminal is out of view", async () => {
    const { connection, asked } = daemon({ [MAKE_GROUP]: "g1" })
    const view = seeing({ x: -5000, y: 0 })
    await placeWanted({ ...placing(connection), seeing: () => view }, into(forms, NO_TABS), WEB, claude)
    const [spot] = placedRects(asked)
    expect(spot && wholly(spot, view)).toBe(true)
  })

  it("goes into the view when nothing says where it came from", async () => {
    const { connection, asked } = daemon()
    const view = seeing({ x: -5000, y: 0 })
    await placeWanted({ ...placing(connection), seeing: () => view }, into(forms, NO_TABS), WEB, {
      ...page,
      beside: null,
    })
    const [spot] = placedRects(asked)
    expect(spot && wholly(spot, view)).toBe(true)
  })

  it("keeps the spot beside its terminal when that is in view", async () => {
    const { connection, asked } = daemon({ [MAKE_GROUP]: "g1" })
    const view = seeing({ x: 0, y: 0 }, 1600, 900)
    await placeWanted({ ...placing(connection), seeing: () => view }, into(forms, NO_TABS), WEB, claude)
    expect(placedRects(asked)).toEqual([expect.objectContaining({ x: 740, y: 50 })])
  })

  it("goes to the centre of the view when nothing is open and nothing says where it came from", async () => {
    const { connection, asked } = daemon()
    const view = seeing({ x: -5000, y: 0 })
    await placeWanted(
      { ...placing(connection), seeing: () => view },
      { workspace: { ...forms, panels: [] }, placed: [], tabs: NO_TABS },
      WEB,
      { ...page, beside: null },
    )
    expect(placedRects(asked)).toEqual([expect.objectContaining({ x: 5300, y: 300, w: 400, h: 300 })])
  })

  it("keeps the old spot when there is no view, as in the list", async () => {
    const { connection, asked } = daemon()
    await placeWanted({ ...placing(connection), seeing: () => undefined }, into(forms, NO_TABS), WEB, {
      ...page,
      beside: null,
    })
    expect(placedRects(asked)).toEqual([expect.objectContaining({ x: 740, y: 50 })])
  })
})

describe("a file opened as a preview", () => {
  const showing = (...files: readonly string[]): Workspace => ({
    ...forms,
    panels: [...forms.panels, ...files.map((panel) => ({ panel, kind: "mozaic:file" }))],
  })
  const preview = (path: string): WantedPanel => ({
    kind: "mozaic:file",
    args: JSON.stringify({ path, preview: true }),
    key: path,
    beside: "terminal:2",
    line: null,
    second: false,
    claude: false,
  })
  const kept = (path: string): WantedPanel => ({ ...preview(path), args: JSON.stringify({ path }) })
  const CLAUDES_FILE = { panel: "file:1", terminal: "terminal:2" }

  it("takes the panel that is already the preview instead of making another", async () => {
    const { connection, asked } = daemon()
    const panel = await placeWanted(
      placing(connection, ["file:1"]),
      into(showing("file:1"), NO_TABS),
      FILE,
      preview("/repo/b.rs"),
    )
    expect(panel).toBe("file:1")
    expect(asked).toEqual([
      { strm: "file:1", typ: "mozaic:file/open-path", payload: { path: "/repo/b.rs", preview: true } },
    ])
  })

  it("makes a panel of its own when there is no preview, and asks it to open as one", async () => {
    const { connection, asked } = daemon()
    const panel = await placeWanted(placing(connection), into(showing("file:1"), NO_TABS), FILE, preview("/repo/b.rs"))
    expect(panel).not.toBe("file:1")
    expect(asked[0]).toEqual({
      strm: panel,
      typ: "mozaic:file/open-path",
      payload: { path: "/repo/b.rs", preview: true },
    })
  })

  it("leaves a panel showing the file alone, and keeps it when the file is opened for keeps", async () => {
    const { connection, asked } = daemon()
    const together = { ...placing(connection, ["file:1"]), keys: new Map([["file:1", "/repo/a.rs"]]) }
    const workspace = into(showing("file:1"), NO_TABS)
    expect(await placeWanted(together, workspace, FILE, preview("/repo/a.rs"))).toBe("file:1")
    expect(asked).toEqual([])
    expect(await placeWanted(together, workspace, FILE, kept("/repo/a.rs"))).toBe("file:1")
    expect(asked).toEqual([{ strm: "file:1", typ: "mozaic:file/keep", payload: {} }])
  })

  it("never replaces a kept panel: another file opens in a panel of its own", async () => {
    const { connection, asked } = daemon()
    const panel = await placeWanted(placing(connection), into(showing("file:1"), NO_TABS), FILE, preview("/repo/c.rs"))
    expect(panel).not.toBe("file:1")
    expect(asked.map(({ strm }) => strm)).not.toContain("file:1")
  })

  it("closes the other previews of an earlier set when the next preview takes the first", async () => {
    const { connection, asked } = daemon()
    const panel = await placeWanted(
      placing(connection, ["file:1", "file:2"]),
      into(showing("file:1", "file:2"), NO_TABS),
      FILE,
      preview("/repo/b.rs"),
    )
    expect(panel).toBe("file:1")
    expect(asked.filter(({ typ }) => typ === "mozaic:workspace/remove-panel").map(({ payload }) => payload)).toEqual([
      { workspace: "forms", panel: "file:2" },
    ])
  })

  it("gives each place in one answer a panel of its own, the first taking the old preview", async () => {
    const { connection, asked } = daemon()
    const together = { ...placing(connection, ["file:1"]), links: [CLAUDES_FILE], now: () => 0 }
    const workspace = into(showing("file:1"), NO_TABS)
    const wanted = (path: string) => ({ ...preview(path), claude: true })
    const first = await placeWanted(together, workspace, FILE, wanted("/repo/b.rs"))
    const second = await placeWanted(together, workspace, FILE, wanted("/repo/c.rs"))
    const third = await placeWanted(together, workspace, FILE, wanted("/repo/b.rs"))
    expect(first).toBe("file:1")
    expect(second).not.toBe("file:1")
    expect(third).not.toBe(second)
    expect(asked.filter(({ typ }) => typ === "mozaic:file/open-path")).toHaveLength(3)
  })

  it("lets the next answer's first place take the preview again", async () => {
    const { connection } = daemon()
    let clock = 0
    const together = { ...placing(connection, ["file:1"]), links: [CLAUDES_FILE], now: () => clock }
    const workspace = into(showing("file:1"), NO_TABS)
    const wanted = { ...preview("/repo/b.rs"), claude: true }
    await placeWanted(together, workspace, FILE, wanted)
    clock = 60_000
    expect(await placeWanted(together, workspace, FILE, { ...wanted, key: "/repo/d.rs" })).toBe("file:1")
  })

  it("is not linked to the terminal it was opened beside when Files opens it", async () => {
    const { connection, asked } = daemon()
    await placeWanted(placing(connection), into(showing(), NO_TABS), FILE, preview("/repo/a.rs"))
    expect(asked.map(({ typ }) => typ)).not.toContain(LINK_PANEL)
  })

  it("is linked to the terminal when its Claude opens it", async () => {
    const { connection, asked } = daemon()
    await placeWanted(placing(connection), into(showing(), NO_TABS), FILE, { ...preview("/repo/a.rs"), claude: true })
    expect(asked.map(({ typ }) => typ)).toContain(LINK_PANEL)
  })

  it("is linked to the terminal when a path in its Claude's answer opens it", async () => {
    const { connection, asked } = daemon()
    await placeWanted(placing(connection), into(showing(), NO_TABS), FILE, { ...preview("/repo/a.rs"), answered: true })
    expect(asked.map(({ typ }) => typ)).toContain(LINK_PANEL)
  })

  it("never replaces the preview of Files with the preview of a path in an answer", async () => {
    const { connection, asked } = daemon()
    const together = { ...placing(connection, ["file:1"]), links: [] }
    const panel = await placeWanted(together, into(showing("file:1"), NO_TABS), FILE, {
      ...preview("/repo/b.rs"),
      answered: true,
    })
    expect(panel).not.toBe("file:1")
    expect(asked.map(({ typ }) => typ)).toContain(LINK_PANEL)
  })

  it("never replaces the preview of Files with the preview of a Claude", async () => {
    const { connection, asked } = daemon()
    const panel = await placeWanted(placing(connection, ["file:1"]), into(showing("file:1"), NO_TABS), FILE, {
      ...preview("/repo/b.rs"),
      claude: true,
    })
    expect(panel).not.toBe("file:1")
    expect(asked.map(({ strm }) => strm)).not.toContain("file:1")
  })

  it("never replaces the preview of a Claude with the preview of Files", async () => {
    const { connection, asked } = daemon()
    const together = { ...placing(connection, ["file:1"]), links: [CLAUDES_FILE] }
    const panel = await placeWanted(together, into(showing("file:1"), NO_TABS), FILE, preview("/repo/b.rs"))
    expect(panel).not.toBe("file:1")
    expect(asked.map(({ strm }) => strm)).not.toContain("file:1")
  })

  it("never replaces the preview of one Claude with the preview of another", async () => {
    const { connection } = daemon()
    const other = { panel: "terminal:3", kind: "mozaic:terminal" }
    const workspace = into({ ...showing("file:1"), panels: [...showing("file:1").panels, other] }, NO_TABS)
    const together = { ...placing(connection, ["file:1"]), links: [CLAUDES_FILE] }
    const wanted = { ...preview("/repo/b.rs"), claude: true, beside: "terminal:3" }
    expect(await placeWanted(together, workspace, FILE, wanted)).not.toBe("file:1")
  })

  it("takes the preview of the same Claude", async () => {
    const { connection } = daemon()
    const together = { ...placing(connection, ["file:1"]), links: [CLAUDES_FILE] }
    const wanted = { ...preview("/repo/b.rs"), claude: true }
    expect(await placeWanted(together, into(showing("file:1"), NO_TABS), FILE, wanted)).toBe("file:1")
  })

  it("is left as an ordinary open for a kind with no preview", async () => {
    const { connection, asked } = daemon()
    const panel = await placeWanted(placing(connection), into(forms, NO_TABS), WEB, {
      ...page,
      args: '{"url":"http://localhost:4201/","preview":true}',
    })
    expect(asked[0]?.strm).toBe(panel)
  })
})

describe("a panel opened from a sketch", () => {
  const sketched = (connection: Connection, links: Placing["links"] = []): Placing => {
    const base = placing(connection, ["file:9"])
    return {
      ...base,
      offered: new Map([...base.offered, ["mozaic:file", FILE], offered("mozaic:sketch", { folder: "folder" })]),
      links,
      keys: new Map([["file:9", "/repo/old.rs"]]),
    }
  }
  const workspace: Workspace = {
    ...forms,
    panels: [...forms.panels, { panel: "sketch:1", kind: "mozaic:sketch" }, { panel: "file:9", kind: "mozaic:file" }],
  }
  const arrangement: Arrangement = {
    ...laid(NO_TABS),
    panels: [
      { panel: "terminal:2", x: 100, y: 50, w: 600, h: 400 },
      { panel: "sketch:1", x: 100, y: 500, w: 600, h: 400 },
      { panel: "file:9", x: 1800, y: 50, w: 400, h: 300 },
    ],
  }
  const here = { workspace, placed: arrangement.panels, tabs: NO_TABS }
  const open = (path: string, more: Partial<WantedPanel> = {}): WantedPanel => ({
    kind: "mozaic:file",
    args: JSON.stringify({ path, preview: true }),
    key: path,
    beside: "sketch:1",
    line: 41,
    second: false,
    claude: true,
    ...more,
  })
  const files = ["/repo/a.rs", "/repo/b.rs", "/repo/c.rs"]

  it("is placed to the sketch's right, the next ones following in the order they were opened", async () => {
    const { connection, asked } = daemon({ [MAKE_GROUP]: "g1" })
    const together = sketched(connection)
    await Promise.all(files.map((path) => placeWanted(together, here, FILE, open(path))))
    expect(placedRects(asked).map(({ x, y }) => [x, y])).toEqual([
      [740, 500],
      [1180, 500],
      [740, 840],
    ])
  })

  it("keeps following the sketch's first one however long you take between clicks", async () => {
    const { connection, asked } = daemon({ [MAKE_GROUP]: "g1" })
    let clock = 0
    const together = { ...sketched(connection), now: () => clock }
    let now = here
    for (const path of files.slice(0, 2)) {
      const panel = await placeWanted(together, now, FILE, open(path))
      const [rect] = placedRects(asked).slice(-1)
      now = {
        ...now,
        workspace: { ...workspace, panels: [...now.workspace.panels, { panel, kind: "mozaic:file" }] },
        placed: [...now.placed, { panel, ...(rect as object) } as (typeof now.placed)[number]],
      }
      clock += 60_000
    }
    expect(placedRects(asked).map(({ x, y }) => [x, y])).toEqual([
      [740, 500],
      [1180, 500],
    ])
  })

  it("is its own panel, kept, not a preview the next one replaces", async () => {
    const { connection, asked } = daemon({ [MAKE_GROUP]: "g1" })
    const together = sketched(connection)
    const [first, second] = await Promise.all(
      files.slice(0, 2).map((path) => placeWanted(together, here, FILE, open(path))),
    )
    expect(first).not.toBe("file:9")
    expect(second).not.toBe(first)
    const opens = asked.filter(({ typ }) => typ === "mozaic:file/open-path")
    expect(opens.map(({ payload }) => payload)).toEqual([
      { path: "/repo/a.rs", preview: false },
      { path: "/repo/b.rs", preview: false },
    ])
  })

  it("joins the sketch's group, or makes one with the sketch, and never the terminal's", async () => {
    const { connection, asked } = daemon({ [MAKE_GROUP]: "g1" })
    const together = sketched(connection)
    const panels = await Promise.all(files.map((path) => placeWanted(together, here, FILE, open(path))))
    const made = asked.filter(({ typ }) => typ === MAKE_GROUP)
    expect(made.map(({ payload }) => payload)).toEqual([
      { workspace: "forms", panels: ["sketch:1", panels[0]], name: null },
    ])
    expect(asked.filter(({ typ }) => typ === JOIN_GROUP).map(({ payload }) => payload)).toEqual(
      panels.slice(1).map((panel) => ({ workspace: "forms", group: "g1", panels: [panel] })),
    )
  })

  it("joins the group the sketch is already in", async () => {
    const { connection, asked } = daemon()
    const inGroup = { ...workspace, groups: [{ group: "g0", name: "Tour", color: "teal", panels: ["sketch:1"] }] }
    const panel = await placeWanted(
      sketched(connection),
      { ...here, workspace: inGroup },
      FILE,
      open(files[0] as string),
    )
    expect(asked.map(({ typ }) => typ)).not.toContain(MAKE_GROUP)
    expect(asked.find(({ typ }) => typ === JOIN_GROUP)?.payload).toEqual({
      workspace: "forms",
      group: "g0",
      panels: [panel],
    })
  })

  it("brings a file that is already open forward instead of opening it twice", async () => {
    const { connection, asked } = daemon()
    const panel = await placeWanted(sketched(connection), here, FILE, open("/repo/old.rs"))
    expect(panel).toBe("file:9")
    expect(asked.map(({ typ }) => typ)).not.toContain("mozaic:file/open-path")
  })

  it("opens a second panel of the same file when asked to", async () => {
    const { connection } = daemon({ [MAKE_GROUP]: "g1" })
    const panel = await placeWanted(sketched(connection), here, FILE, open("/repo/old.rs", { second: true }))
    expect(panel).not.toBe("file:9")
  })

  it("tells no terminal it opened a panel, and links it to the sketch's terminal only when the sketch has one", async () => {
    const { connection, asked } = daemon({ [MAKE_GROUP]: "g1" })
    await placeWanted(sketched(connection), here, FILE, open(files[0] as string))
    expect(asked.map(({ typ }) => typ)).not.toContain(NOTE_OPENED)
    expect(asked.map(({ typ }) => typ)).not.toContain(LINK_PANEL)
    const linked = daemon({ [MAKE_GROUP]: "g1" })
    await placeWanted(
      sketched(linked.connection, [{ panel: "sketch:1", terminal: "terminal:2" }]),
      here,
      FILE,
      open(files[0] as string),
    )
    expect(linked.asked.find(({ typ }) => typ === LINK_PANEL)?.payload).toMatchObject({ terminal: "terminal:2" })
  })

  it("is placed beside the sketch even when the terminal it goes with is elsewhere", async () => {
    const { connection, asked } = daemon({ [MAKE_GROUP]: "g1" })
    const links = [{ panel: "sketch:1", terminal: "terminal:2" }]
    await placeWanted(sketched(connection, links), here, FILE, open(files[0] as string))
    expect(placedRects(asked).map(({ x, y }) => [x, y])).toEqual([[740, 500]])
  })

  it("is left as it was for a panel that is not a sketch", async () => {
    const { connection, asked } = daemon({ [MAKE_GROUP]: "g1" })
    await placeWanted(sketched(connection), here, FILE, open(files[0] as string, { beside: "terminal:2" }))
    expect(asked.find(({ typ }) => typ === "mozaic:file/open-path")?.payload).toEqual({
      path: "/repo/a.rs",
      preview: true,
    })
  })
})

describe("a definition opened from a file", () => {
  const hosted = (connection: Connection): Placing => {
    const base = placing(connection, [])
    return { ...base, offered: new Map([...base.offered, ["mozaic:file", FILE]]), keys: new Map() }
  }
  const workspace: Workspace = {
    ...forms,
    panels: [...forms.panels, { panel: "file:9", kind: "mozaic:file" }],
  }
  const arrangement: Arrangement = {
    ...laid(NO_TABS),
    panels: [
      { panel: "terminal:2", x: 100, y: 50, w: 600, h: 400 },
      { panel: "file:9", x: 100, y: 500, w: 600, h: 400 },
    ],
  }
  const here = { workspace, placed: arrangement.panels, tabs: NO_TABS }
  const definition = (path: string, more: Partial<WantedPanel> = {}): WantedPanel => ({
    kind: "mozaic:file",
    args: JSON.stringify({ path, preview: true }),
    key: path,
    beside: "file:9",
    line: 12,
    second: false,
    claude: false,
    owned: true,
    ...more,
  })

  it("is placed to the file's right, the next ones following in the order they were opened", async () => {
    const { connection, asked } = daemon({ [MAKE_GROUP]: "g1" })
    const together = hosted(connection)
    await Promise.all(["/repo/a.rs", "/repo/b.rs"].map((path) => placeWanted(together, here, FILE, definition(path))))
    expect(placedRects(asked).map(({ x, y }) => [x, y])).toEqual([
      [740, 500],
      [1180, 500],
    ])
  })

  it("is a kept panel of its own, not a preview the next one replaces", async () => {
    const { connection, asked } = daemon({ [MAKE_GROUP]: "g1" })
    await placeWanted(hosted(connection), here, FILE, definition("/repo/a.rs"))
    const opens = asked.filter(({ typ }) => typ === "mozaic:file/open-path")
    expect(opens.map(({ payload }) => payload)).toEqual([{ path: "/repo/a.rs", preview: false }])
  })
})

describe("a definition opened from a file panel", () => {
  const files: Workspace = {
    ...forms,
    panels: [...forms.panels, { panel: "file:1", kind: "mozaic:file" }, { panel: "file:2", kind: "mozaic:file" }],
  }
  const shown = new Map([
    ["file:1", { first: 10, last: 20 }],
    ["file:2", null],
  ])
  const keyed = (connection: Connection): Placing => ({
    ...placing(connection),
    keys: new Map([
      ["file:1", "/repo/a.rs"],
      ["file:2", "/repo/b.rs"],
    ]),
  })
  const definition = (path: string, line: number): WantedPanel => ({
    kind: "mozaic:file",
    args: JSON.stringify({ path }),
    key: path,
    beside: "file:1",
    line,
    second: false,
    claude: false,
    owned: true,
    reaches: (panel) => inView(shown.get(panel) ?? null, line),
  })
  const tabs = { open: [], active: null, tiling: "one" } as const

  it("goes to the same panel when the line is inside what it shows", async () => {
    const { connection } = daemon()
    expect(await placeWanted(keyed(connection), into(files, tabs), FILE, definition("/repo/a.rs", 15))).toBe("file:1")
  })

  it("prefers the panel it was asked from over another that shows the same file", async () => {
    const { connection } = daemon()
    const both: Workspace = { ...files, panels: [...files.panels, { panel: "file:3", kind: "mozaic:file" }] }
    const placed: Placing = {
      ...keyed(connection),
      keys: new Map([
        ["file:1", "/repo/a.rs"],
        ["file:3", "/repo/a.rs"],
      ]),
    }
    expect(await placeWanted(placed, into(both, tabs), FILE, definition("/repo/a.rs", 15))).toBe("file:1")
  })

  it("opens a new panel when the line is outside what the same panel shows", async () => {
    const { connection } = daemon()
    const panel = await placeWanted(keyed(connection), into(files, tabs), FILE, definition("/repo/a.rs", 40))
    expect(panel).not.toBe("file:1")
  })

  it("goes to another open panel that shows the whole file", async () => {
    const { connection } = daemon()
    expect(await placeWanted(keyed(connection), into(files, tabs), FILE, definition("/repo/b.rs", 90))).toBe("file:2")
  })

  it("opens a new panel for a file that is not open", async () => {
    const { connection } = daemon()
    const panel = await placeWanted(keyed(connection), into(files, tabs), FILE, definition("/repo/c.rs", 3))
    expect(["file:1", "file:2"]).not.toContain(panel)
  })
})

describe("a definition that replaces the panel it was asked from", () => {
  const files: Workspace = {
    ...forms,
    panels: [...forms.panels, { panel: "file:1", kind: "mozaic:file" }],
  }
  const hosted = (connection: Connection): Placing => {
    const base = placing(connection)
    return {
      ...base,
      offered: new Map([...base.offered, ["mozaic:file", FILE]]),
      keys: new Map([["file:1", "/repo/a.rs"]]),
    }
  }
  const replacing = (more: Partial<WantedPanel> = {}): WantedPanel => ({
    kind: "mozaic:file",
    args: JSON.stringify({ path: "/repo/b.rs" }),
    key: "/repo/b.rs",
    beside: "file:1",
    line: 4,
    second: false,
    claude: false,
    owned: true,
    how: "replace",
    inPlace: true,
    ...more,
  })

  it("opens the new file in that panel and starts no other", async () => {
    const { connection, asked } = daemon()
    const panel = await placeWanted(hosted(connection), into(files, NO_TABS), FILE, replacing())
    expect(panel).toBe("file:1")
    expect(asked.map(({ strm, typ, payload }) => [strm, typ, payload])).toEqual([
      ["file:1", "mozaic:file/open-path", { path: "/repo/b.rs" }],
    ])
  })

  it("opens beside instead when it was asked to open beside", async () => {
    const { connection, asked } = daemon()
    const panel = await placeWanted(hosted(connection), into(files, NO_TABS), FILE, replacing({ how: "beside" }))
    expect(panel).not.toBe("file:1")
    expect(asked.some(({ typ }) => typ === "mozaic:canvas/place")).toBe(true)
  })

  it("opens beside when the panel it was asked from is not a file", async () => {
    const { connection } = daemon()
    const panel = await placeWanted(hosted(connection), into(forms, NO_TABS), FILE, replacing({ beside: "terminal:2" }))
    expect(panel).not.toBe("terminal:2")
  })
})

describe("a peeked panel kept as a panel", () => {
  it("is placed to the right of the panel it was peeked over, without being opened again", async () => {
    const { connection, asked } = daemon()
    await adoptPanel(
      placing(connection),
      { workspace: forms, placed: laid(NO_TABS).panels },
      FILE,
      "panel:peeked",
      "{}",
      "/repo/a.rs",
      "terminal:2",
    )
    expect(asked.some(({ typ }) => typ === "mozaic:file/open-path")).toBe(false)
    expect(asked.map(({ typ }) => typ)).toEqual(["mozaic:canvas/place", "mozaic:workspace/add-panel"])
    const [put] = placedRects(asked)
    expect(put?.x).toBeGreaterThanOrEqual(700)
    expect(put?.y).toBe(50)
  })
})

describe("a file chosen from a references list", () => {
  const hosted = (connection: Connection): Placing => {
    const base = placing(connection, [])
    return { ...base, offered: new Map([...base.offered, ["mozaic:file", FILE]]), keys: new Map() }
  }
  const workspace: Workspace = {
    ...forms,
    panels: [...forms.panels, { panel: "file:9", kind: "mozaic:file" }],
  }
  const arrangement: Arrangement = {
    ...laid(NO_TABS),
    panels: [
      { panel: "terminal:2", x: 100, y: 50, w: 600, h: 400 },
      { panel: "file:9", x: 100, y: 500, w: 600, h: 400 },
    ],
  }
  const here = { workspace, placed: arrangement.panels, tabs: NO_TABS }
  const chosen = (beside: string): WantedPanel =>
    overPeek(
      {
        kind: "mozaic:file",
        args: JSON.stringify({ path: "/repo/a.rs", preview: true }),
        key: "/repo/a.rs",
        beside,
        line: 12,
        second: false,
        claude: false,
        owned: true,
      },
      { panel: "refs:peek", beside: "file:9" },
    )

  it("opens beside the panel the peeked list covers, as it does beside a list that is a panel", async () => {
    const peeked = daemon({ [MAKE_GROUP]: "g1" })
    await placeWanted(hosted(peeked.connection), here, FILE, chosen("refs:peek"))
    const full = daemon({ [MAKE_GROUP]: "g1" })
    await placeWanted(hosted(full.connection), here, FILE, chosen("file:9"))
    expect(placedRects(peeked.asked).map(({ x, y }) => [x, y])).toEqual([[740, 500]])
    expect(placedRects(full.asked).map(({ x, y }) => [x, y])).toEqual([[740, 500]])
  })

  it("is left as it was when it was not asked from the peek", () => {
    const from = {
      kind: "mozaic:file",
      args: "{}",
      key: null,
      beside: "file:9",
      line: null,
      second: false,
      claude: false,
    }
    expect(overPeek(from, { panel: "refs:peek", beside: "terminal:2" })).toBe(from)
    expect(overPeek(from, null)).toBe(from)
    expect(overPeek({ ...from, beside: "refs:peek" }, { panel: null, beside: "file:9" }).beside).toBe("refs:peek")
  })
})
