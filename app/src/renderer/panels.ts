import { useAtomValue } from "@effect/atom-react"
import { toJson } from "@mozaic/wit-json"
import { Effect, Option, Schema, Stream } from "effect"
import { useMemo } from "react"
import { type PanelOpening, UseSizeForNew } from "../generated/mozaic_canvas.ts"
import { ContentRef } from "../generated/mozaic_common.ts"
import {
  type Arrangement,
  Camera,
  type DockedPanel,
  type Layout,
  type LayoutView,
  type Panel,
  Placed,
  Tabs,
} from "../generated/mozaic_ui.ts"
import type { PanelWanted } from "../generated/mozaic_window.ts"
import {
  AddFolder,
  AddPanel,
  type ClosedPanel,
  ClosePanel,
  ColorGroup,
  CreateWorkspace,
  DismissSuggestion,
  ForgetClosed,
  JoinGroup,
  LeaveGroup,
  type Link,
  LinkPanel,
  MakeGroup,
  OpenWorkspace,
  RemoveFolder,
  RemovePanel,
  RenameGroup,
  RenamePanel,
  type TemplateAsked,
  UnlinkGroup,
  type Workspace,
} from "../generated/mozaic_workspace.ts"
import { confirmed } from "./alerts.ts"
import { appPanel } from "./apps.ts"
import { layoutProviderAtom, type OfferedLayout, type OfferedPanel, POOL, shownContent } from "./atoms.ts"
import {
  arranged,
  besideOf,
  freshSpread,
  inSight,
  nextPlace,
  ownerOf,
  type PanelSize,
  type Rect,
  type Spread,
  type Stored,
  sameRect,
  spreadSpot,
  type View,
  whole,
} from "./canvas.ts"
import type { Connection } from "./connection.ts"
import { drawnSize } from "./diagram.ts"
import {
  ADD_FOLDER,
  ADD_PANEL,
  CLOSE_PANEL,
  CLOSE_WORKSPACE,
  COLOR_GROUP,
  CREATE_WORKSPACE,
  DISMISS_SUGGESTION,
  FILE_LOAD,
  FORGET_CLOSED,
  JOIN_GROUP,
  LEAVE_GROUP,
  LINK_PANEL,
  MAKE_GROUP,
  NOTE_OPENED,
  OPEN_WORKSPACE,
  REMEMBER_SIZE,
  REMOVE_FOLDER,
  REMOVE_PANEL,
  RENAME_GROUP,
  RENAME_PANEL,
  SCALE_TEXT,
  SKETCH_BLOCKS,
  UNLINK_GROUP,
  USE_SIZE_FOR_NEW,
  USE_TEXT_FOR_KIND,
} from "./hosts.ts"
import { APP, SKETCH, TERMINAL } from "./kinds.ts"
import {
  contentOf,
  type Fitting,
  fittingFor,
  type Remembered,
  rememberedSize,
  type Sizes,
  sizedFor,
  sizeKindOf,
} from "./panelSizing.ts"
import { ownPanels } from "./pool.ts"
import { answered } from "./requests.ts"
import { members, opened, preferred, type TabState } from "./tabs.ts"
import { nodeTextWidth } from "./textWidth.ts"

const pool = (connection: Connection) => ({ connection, stream: POOL })

const NO_LAYOUT = "No installed extension lays out workspaces"
const NO_DOCKING = "The installed layout can't dock panels in sidebars"
const encodePlaced = Schema.encodeSync(Placed)

export type Laying = { readonly connection: Connection; readonly layout: OfferedLayout | null }

export const useLaying = (connection: Connection): Laying => {
  const layout = useAtomValue(layoutProviderAtom)
  return useMemo(() => ({ connection, layout }), [connection, layout])
}

const laid = ({ connection, layout }: Laying, stream: string, request: keyof Layout, payload: string) => {
  const named = layout?.value[request] ?? null
  if (layout === null) return Promise.reject(new Error(NO_LAYOUT))
  if (named === null) return Promise.reject(new Error(NO_DOCKING))
  return answered({ connection, stream }, `${layout.pkg}/${named}`, payload)
}

export const place = (laying: Laying, workspace: string, panel: string, rect: Rect) =>
  laid(laying, workspace, "place", toJson(encodePlaced({ panel, ...whole(rect) })))

export const placeAll = (laying: Laying, workspace: string, rects: ReadonlyMap<string, Rect>) =>
  laid(
    laying,
    workspace,
    "placeAll",
    toJson({ panels: [...rects].map(([panel, rect]) => encodePlaced({ panel, ...whole(rect) })) }),
  )

export const showAs = (laying: Laying, workspace: string, view: LayoutView) =>
  laid(laying, workspace, "view", toJson({ view }))

export const collapseGroup = (laying: Laying, workspace: string, group: string, collapsed: boolean) =>
  laid(laying, workspace, "collapseGroup", toJson({ group, collapsed }))

export const collapsePanel = (laying: Laying, workspace: string, panel: string, collapsed: boolean) =>
  laid(laying, workspace, "collapsePanel", toJson({ panel, collapsed }))

export const arrangeSections = (laying: Laying, stream: string, sections: readonly string[] | null) =>
  laid(laying, stream, "sections", toJson({ sections }))

export const dockPanels = (laying: Laying, panels: readonly DockedPanel[]) =>
  laid(laying, POOL, "dock", toJson({ panels }))

export const moveCamera = (laying: Laying, workspace: string, camera: Stored) =>
  laid(laying, workspace, "camera", toJson(Schema.encodeSync(Camera)(camera)))

export const setTabs = (laying: Laying, workspace: string, tabs: Tabs) =>
  laid(laying, workspace, "tabs", toJson(Schema.encodeSync(Tabs)(tabs)))

export const include = (connection: Connection, workspace: string, panel: string, kind: string) =>
  answered(pool(connection), ADD_PANEL, toJson(Schema.encodeSync(AddPanel)({ workspace, panel, kind })))

export const includeAt = async (laying: Laying, workspace: string, panel: string, kind: string, rect: Rect) => {
  await place(laying, workspace, panel, rect)
  await include(laying.connection, workspace, panel, kind)
}

export const addFolder = (connection: Connection, workspace: string, folder: string) =>
  answered(pool(connection), ADD_FOLDER, toJson(Schema.encodeSync(AddFolder)({ workspace, folder })))

export const removeFolder = (connection: Connection, workspace: string, folder: string) =>
  answered(pool(connection), REMOVE_FOLDER, toJson(Schema.encodeSync(RemoveFolder)({ workspace, folder })))

export const closePanel = async (
  connection: Connection,
  workspace: string,
  panel: string,
  end: (() => void) | undefined,
) => {
  await answered(pool(connection), REMOVE_PANEL, toJson(Schema.encodeSync(RemovePanel)({ workspace, panel })))
  end?.()
}

export const closeToReopen = async (connection: Connection, closed: ClosedPanel, end: (() => void) | undefined) => {
  await answered(pool(connection), CLOSE_PANEL, toJson(Schema.encodeSync(ClosePanel)({ closed })))
  end?.()
}

export const forgetClosed = (connection: Connection, panel: string) =>
  answered(pool(connection), FORGET_CLOSED, toJson(Schema.encodeSync(ForgetClosed)({ panel })))

export const closeWorkspace = async (
  connection: Connection,
  workspace: Workspace,
  workspaces: readonly Workspace[],
  end: (panel: string, kind: string) => void,
) => {
  const own = ownPanels(workspaces, workspace.workspace)
  const closing =
    own.length === 1
      ? "Its one panel closes too, and anything running in it stops."
      : `Its ${own.length} panels close too, and anything running in them stops.`
  if (own.length > 0 && !(await confirmed(`Close ${workspace.name}?`, closing, "Close"))) return
  await answered(pool(connection), CLOSE_WORKSPACE, toJson({ workspace: workspace.workspace }))
  for (const { panel, kind } of own) end(panel, kind)
}

export const makeGroup = async (
  connection: Connection,
  workspace: string,
  panels: readonly string[],
  name: string | null = null,
) =>
  String(
    await answered(pool(connection), MAKE_GROUP, toJson(Schema.encodeSync(MakeGroup)({ workspace, panels, name }))),
  )

export const joinGroup = (connection: Connection, workspace: string, group: string, panels: readonly string[]) =>
  answered(pool(connection), JOIN_GROUP, toJson(Schema.encodeSync(JoinGroup)({ workspace, group, panels })))

export const leaveGroup = (connection: Connection, workspace: string, panel: string) =>
  answered(pool(connection), LEAVE_GROUP, toJson(Schema.encodeSync(LeaveGroup)({ workspace, panel })))

export const renameGroup = (connection: Connection, workspace: string, group: string, name: string) =>
  answered(pool(connection), RENAME_GROUP, toJson(Schema.encodeSync(RenameGroup)({ workspace, group, name })))

export const renamePanel = (connection: Connection, panel: string, name: string | null) =>
  answered(pool(connection), RENAME_PANEL, toJson(Schema.encodeSync(RenamePanel)({ panel, name })))

export const colorGroup = (connection: Connection, workspace: string, group: string, color: string) =>
  answered(pool(connection), COLOR_GROUP, toJson(Schema.encodeSync(ColorGroup)({ workspace, group, color })))

export const linkPanel = (connection: Connection, panel: string, terminal: string) =>
  answered(pool(connection), LINK_PANEL, toJson(Schema.encodeSync(LinkPanel)({ panel, terminal })))

export const standAlone = (connection: Connection, workspace: string, panel: string) =>
  answered(
    pool(connection),
    DISMISS_SUGGESTION,
    toJson(Schema.encodeSync(DismissSuggestion)({ workspace, key: panel })),
  )

export const unlinkGroup = (connection: Connection, workspace: string, group: string) =>
  answered(pool(connection), UNLINK_GROUP, toJson(Schema.encodeSync(UnlinkGroup)({ workspace, group })))

export const openWorkspace = (connection: Connection, workspace: string) =>
  answered(pool(connection), OPEN_WORKSPACE, toJson(Schema.encodeSync(OpenWorkspace)({ workspace })))

type Look = { readonly glyph: string | null; readonly color: string | null }

export const startWorkspace = async (connection: Connection, name: string, look: Look = { glyph: null, color: null }) =>
  String(
    await answered(pool(connection), CREATE_WORKSPACE, toJson(Schema.encodeSync(CreateWorkspace)({ name, ...look }))),
  )

export const dropWorkspace = (connection: Connection, workspace: string) =>
  answered(pool(connection), CLOSE_WORKSPACE, toJson({ workspace }))

export const createWorkspace = async (
  connection: Connection,
  name: string,
  look: Look = { glyph: null, color: null },
) => {
  const workspace = await startWorkspace(connection, name, look)
  await openWorkspace(connection, workspace)
  return workspace
}

export const skippedProblem = (skipped: readonly string[]) =>
  skipped.length === 0 ? undefined : `Opened, but skipped ${skipped.join(", ")}: no installed extension opens that type`

export const openTemplate = async (
  laying: Laying,
  { template, folders }: TemplateAsked,
  offered: ReadonlyMap<string, OfferedPanel>,
) => {
  const { connection } = laying
  const workspace = await createWorkspace(connection, template.name, { glyph: template.glyph, color: template.color })
  for (const folder of folders) await addFolder(connection, workspace, folder)
  const places = new Map(template.places.map(({ panel, x, y, w, h }) => [panel, { x, y, w, h }]))
  const opened = new Map<string, string>()
  const skipped: string[] = []
  for (const panel of template.panels) {
    const kept = offered.get(panel.kind)
    const rect = places.get(panel.id) ?? nextPlace([...places.values()])
    places.set(panel.id, rect)
    if (panel.kind === APP && panel.path) {
      const shown = appPanel(panel.path)
      await includeAt(laying, workspace, shown, APP, rect)
      opened.set(panel.id, shown)
    } else if (kept && (kept.panel.ask === null || panel.path)) {
      const given = Object.entries({ view: panel.view, cwd: panel.cwd, run: panel.run }).filter(([, value]) => value)
      const payload = openPayload(kept, panel.path, Object.fromEntries(given))
      opened.set(panel.id, await newOfferedPanel(laying, workspace, kept, payload, rect))
    } else {
      skipped.push(panel.id)
    }
  }
  const members = (ids: readonly string[]) => ids.flatMap((id) => opened.get(id) ?? [])
  for (const group of template.groups) {
    const panels = members(group.panels)
    if (panels.length === 0) continue
    const made = await makeGroup(connection, workspace, panels)
    await renameGroup(connection, workspace, made, group.name)
    if (group.color) await colorGroup(connection, workspace, made, group.color)
    if (template.collapsedGroups.includes(group.name)) await collapseGroup(laying, workspace, made, true)
  }
  for (const panel of members(template.collapsed)) await collapsePanel(laying, workspace, panel, true)
  if (template.view === "list") await showAs(laying, workspace, "lst")
  return { workspace, skipped }
}

export const newPanelLabel = ({ title, label, ask }: Panel) => label ?? `New ${title}${ask === null ? "" : "…"}`

export const hereFor = ({ panel }: OfferedPanel, args: string): Readonly<Record<string, unknown>> =>
  panel.here === true ? JSON.parse(args) : {}

export const openPayload = (
  { panel }: OfferedPanel,
  answer: string | null,
  more: Readonly<Record<string, unknown>> = {},
) => JSON.stringify({ ...(panel.ask === null || answer === null ? {} : { [panel.ask.field]: answer }), ...more })

export const startedPanel = async (connection: Connection, { pkg, panel: offered }: OfferedPanel, payload: string) => {
  const panel = `panel:${crypto.randomUUID()}`
  if (offered.open !== null) await answered({ connection, stream: panel }, `${pkg}/${offered.open}`, payload)
  return panel
}

const decodeLoaded = Schema.decodeUnknownSync(Schema.Struct({ content: ContentRef }))

const decodeBlocks = Schema.decodeUnknownSync(Schema.Array(Schema.Unknown))

const decodeSketchPath = Schema.decodeUnknownSync(Schema.fromJsonString(Schema.Struct({ path: Schema.String })))

export const contentSize = (
  connection: Connection,
  kind: string,
  panel: string,
  payload: string,
): Promise<PanelSize | undefined> => {
  const asking = { connection, stream: panel }
  return contentOf({
    kind,
    fileText: async () => {
      const { content } = decodeLoaded(await answered(asking, FILE_LOAD, "{}"))
      return (await Effect.runPromise(connection.read(content.hash))) ?? ""
    },
    sketchBlocks: async () =>
      decodeBlocks(await answered(asking, SKETCH_BLOCKS, JSON.stringify({ path: decodeSketchPath(payload).path })))
        .length,
  })
}

export const measuredSize = async (
  connection: Connection,
  { sizing, most }: Fitting,
  kind: string,
  panel: string,
  payload: string,
): Promise<PanelSize> =>
  sizing === "fixed" ? most : sizedFor(sizing, most, await contentSize(connection, kind, panel, payload))

export const scaleText = (connection: Connection, scope: string, scale: number) =>
  answered(pool(connection), SCALE_TEXT, JSON.stringify({ scope, percent: Math.round(scale * 100) }))

export const setTextForKind = (connection: Connection, kind: string, percent: number) =>
  answered(
    pool(connection),
    USE_TEXT_FOR_KIND,
    JSON.stringify({ kind: sizeKindOf(kind), percent: Math.round(percent) }),
  )

export const rememberSize = (connection: Connection, kind: string, key: string, { w, h }: PanelSize) =>
  answered(pool(connection), REMEMBER_SIZE, JSON.stringify({ kind, key, width: Math.round(w), height: Math.round(h) }))

export const keepSizeForNew = (
  connection: Connection,
  stream: string,
  kind: string,
  { w, h }: PanelSize,
): Promise<unknown> =>
  answered(
    { connection, stream },
    USE_SIZE_FOR_NEW,
    toJson(Schema.encodeSync(UseSizeForNew)({ kind: sizeKindOf(kind), width: Math.round(w), height: Math.round(h) })),
  )

export const bareSize = async (connection: Connection, { pkg, panel }: OfferedPanel, started: string) => {
  const first = await Effect.runPromise(connection.watch(started, `${pkg}/${panel.query}`, "{}").pipe(Stream.runHead))
  const shown = Option.map(first, shownContent)
  return drawnSize(Option.isSome(shown) && "value" in shown.value ? shown.value.value : [], nodeTextWidth)
}

const sizeOf = (connection: Connection, fitting: Fitting, offered: OfferedPanel, started: string, payload: string) =>
  offered.panel.bare === true
    ? bareSize(connection, offered, started)
    : measuredSize(connection, fitting, offered.kind, started, payload)

export const declaredSize = ({ width, height }: Panel, rect: Rect): Rect => ({
  ...rect,
  w: width ?? rect.w,
  h: height ?? rect.h,
})

export const newOfferedPanel = async (
  laying: Laying,
  workspace: string,
  offered: OfferedPanel,
  payload: string,
  rect?: Rect,
  fitting?: Fitting,
  remembered?: PanelSize,
) => {
  const { connection } = laying
  const panel = await startedPanel(connection, offered, payload)
  if (rect) {
    const declared = offered.panel.width !== null || offered.panel.height !== null
    const sized = declaredSize(offered.panel, rect)
    const size =
      remembered ??
      (fitting && !declared ? await measuredSize(connection, fitting, offered.kind, panel, payload) : sized)
    await includeAt(laying, workspace, panel, offered.kind, { ...rect, w: size.w, h: size.h })
  } else await include(connection, workspace, panel, offered.kind)
  return panel
}

export type WantedPanel = PanelWanted & {
  readonly second: boolean
  readonly claude: boolean
  readonly owned?: boolean
  readonly answered?: boolean
  readonly reaches?: (panel: string) => boolean
  readonly clicked?: boolean
  readonly nearby?: boolean
  readonly how?: PanelOpening
  readonly inPlace?: boolean
}

export type Batch = Spread & { readonly group: Promise<string | undefined>; readonly preview?: boolean }

export type Spreads = Map<string, Batch>

export type Placing = {
  readonly laying: Laying
  readonly offered: ReadonlyMap<string, OfferedPanel>
  readonly keys: ReadonlyMap<string, string>
  readonly links: readonly Link[]
  readonly sizes: Sizes
  readonly remembered: readonly Remembered[]
  readonly spreads: Spreads
  readonly now: () => number
  readonly titleOf: (panel: string) => string
  readonly previewing: ReadonlySet<string>
  readonly seeing?: () => View | undefined
}

export type Into = { readonly workspace: Workspace; readonly placed: readonly Placed[]; readonly tabs: TabState }

const decodePreview = Schema.decodeUnknownOption(
  Schema.fromJsonString(Schema.Struct({ preview: Schema.Literal(true) })),
)

const asksPreview = (args: string) => Option.isSome(decodePreview(args))

const previewable = ({ panel }: OfferedPanel) => panel.preview !== null && panel.open !== null

const FILES = "files"

const sourceOf = (links: readonly Link[], panel: string) =>
  links.find((link) => link.panel === panel)?.terminal ?? FILES

const keptArgs = (args: string) => (asksPreview(args) ? JSON.stringify({ ...JSON.parse(args), preview: false }) : args)

const continued = (batch: Batch | undefined, present: readonly Rect[], now: number) => {
  if (batch === undefined || freshSpread(batch, now)) return batch
  const rects = batch.rects.filter((rect) => present.some((each) => sameRect(each, rect)))
  return rects.length === 0 ? undefined : { ...batch, rects }
}

export const keepPreview = (connection: Connection, { pkg, panel }: OfferedPanel, preview: string) =>
  panel.keep === null ? Promise.resolve() : answered({ connection, stream: preview }, `${pkg}/${panel.keep}`, "{}")

export const reopenPanel = (connection: Connection, { pkg, panel }: OfferedPanel, stream: string, args: string) =>
  panel.open === null ? Promise.resolve() : answered({ connection, stream }, `${pkg}/${panel.open}`, args)

const noteOpened = (connection: Connection, terminal: string, panel: string) =>
  answered({ connection, stream: terminal }, NOTE_OPENED, JSON.stringify({ panel })).catch(() => undefined)

type Joining = {
  readonly ready: Promise<string | undefined>
  readonly settle: (group: string | undefined) => void
  readonly fresh: boolean
}

const joining = (batch: Batch | undefined, group: string | undefined): Joining => {
  let settle: (group: string | undefined) => void = () => undefined
  const ready =
    batch?.group ??
    (group === undefined
      ? new Promise<string | undefined>((resolve) => {
          settle = resolve
        })
      : Promise.resolve(group))
  return { ready, settle, fresh: batch === undefined && group === undefined }
}

const groupFor = async (
  { laying, titleOf }: Placing,
  workspace: string,
  owner: string,
  panel: string,
  { ready, settle, fresh }: Joining,
) => {
  const { connection } = laying
  if (!fresh) {
    const found = await ready
    return found === undefined ? undefined : joinGroup(connection, workspace, found, [panel])
  }
  try {
    const made = await makeGroup(connection, workspace, [owner, panel])
    settle(made)
    await renameGroup(connection, workspace, made, titleOf(owner))
  } finally {
    settle(undefined)
  }
}

export const placeWanted = async (
  placing: Placing,
  { workspace, placed, tabs }: Into,
  kept: OfferedPanel,
  wanted: WantedPanel,
) => {
  const { key, beside, second, claude } = wanted
  const { laying, keys, links, sizes, remembered, spreads, now, previewing } = placing
  const showing = workspace.panels.filter(
    (panel) =>
      panel.kind === kept.kind &&
      key !== null &&
      keys.get(panel.panel) === key &&
      (wanted.reaches?.(panel.panel) ?? true),
  )
  const kinds = new Map(workspace.panels.map(({ panel, kind }) => [panel, kind]))
  const owns = (panel: string) => kinds.get(panel) === TERMINAL
  const terminal = wanted.nearby === true ? undefined : ownerOf(beside, owns, links)
  const sketch = beside !== null && (kinds.get(beside) === SKETCH || wanted.owned === true) ? beside : undefined
  const owner = sketch ?? (claude ? terminal : undefined)
  const args = sketch === undefined ? wanted.args : keptArgs(wanted.args)
  const hers = claude || wanted.answered === true
  const source = hers && terminal !== undefined ? terminal : FILES
  const sharing = previewable(kept)
  const wantsPreview = sharing && asksPreview(args)
  const continuing =
    wantsPreview && claude && terminal !== undefined && freshSpread(spreads.get(terminal), now())?.preview === true
  const origin = wanted.owned === true ? showing.find(({ panel }) => panel === beside) : undefined
  const existing = second || continuing ? undefined : (origin ?? preferred(tabs, showing))
  if (existing) {
    if (sharing && !wantsPreview && previewing.has(existing.panel))
      await keepPreview(laying.connection, kept, existing.panel)
    if (claude && terminal && sketch === undefined) await noteOpened(laying.connection, terminal, existing.panel)
    return existing.panel
  }
  if (wanted.how === "replace" && wanted.inPlace === true && beside !== null && kinds.get(beside) === kept.kind) {
    await reopenPanel(laying.connection, kept, beside, args)
    return beside
  }
  const rects = arranged([...kinds.keys()], placed)
  const [replaced, ...extras] =
    wantsPreview && !continuing
      ? workspace.panels.filter(
          ({ panel, kind }) => kind === kept.kind && previewing.has(panel) && sourceOf(links, panel) === source,
        )
      : []
  if (replaced) {
    await reopenPanel(laying.connection, kept, replaced.panel, args)
    for (const extra of extras) await closePanel(laying.connection, workspace.workspace, extra.panel, undefined)
    const rect = rects.get(replaced.panel)
    if (claude && terminal) {
      if (rect)
        spreads.set(terminal, {
          origin: rect,
          rects: [rect],
          at: now(),
          group: Promise.resolve(workspace.groups.find((each) => each.panels.includes(replaced.panel))?.group),
          preview: true,
        })
      await noteOpened(laying.connection, terminal, replaced.panel)
    }
    return replaced.panel
  }
  const started = await startedPanel(laying.connection, kept, args)
  const size =
    rememberedSize(remembered, kept.kind, key) ??
    (await sizeOf(laying.connection, fittingFor(sizes, kept.kind), kept, started, args))
  const near = beside === null ? undefined : rects.get(beside)
  const view = placing.seeing?.()
  if (owner === undefined) {
    const all = [...rects.values()]
    const place = inSight(view, besideOf(near, all, size), near, all, near !== undefined)
    await includeAt(laying, workspace.workspace, started, kept.kind, place)
    if (terminal && (hers || !wantsPreview)) await linkPanel(laying.connection, started, terminal)
    return started
  }
  const ownerRect = rects.get(owner)
  const group = workspace.groups.find((each) => each.panels.includes(owner))
  const joined = new Set(group?.panels ?? [owner])
  const earlier = spreads.get(owner)
  const batch = sketch === undefined ? freshSpread(earlier, now()) : continued(earlier, [...rects.values()], now())
  const reserved = batch?.rects ?? []
  const members = [...[...joined].flatMap((panel) => rects.get(panel) ?? []), ...reserved]
  const others = [...rects]
    .filter(([panel, rect]) => !joined.has(panel) && !reserved.some((each) => sameRect(each, rect)))
    .map(([, rect]) => rect)
  const all = [...rects.values()]
  const place = inSight(
    view,
    ownerRect ? spreadSpot(ownerRect, size, members, others, batch) : besideOf(near, all, size),
    ownerRect ?? near,
    all,
    ownerRect !== undefined || near !== undefined,
  )
  const joins = joining(freshSpread(batch, now()), group?.group)
  spreads.set(owner, {
    origin: batch?.origin ?? place,
    rects: [...reserved, place],
    at: now(),
    group: joins.ready,
    preview: wantsPreview,
  })
  await includeAt(laying, workspace.workspace, started, kept.kind, place)
  if (terminal) await linkPanel(laying.connection, started, terminal)
  await groupFor(placing, workspace.workspace, owner, started, joins)
  if (sketch === undefined) await noteOpened(laying.connection, owner, started)
  return started
}

export const adoptPanel = async (
  { laying, sizes, remembered }: Placing,
  { workspace, placed }: Pick<Into, "workspace" | "placed">,
  kept: OfferedPanel,
  panel: string,
  args: string,
  key: string | null,
  beside: string | null,
) => {
  const rects = arranged(
    workspace.panels.map((held) => held.panel),
    placed,
  )
  const size =
    rememberedSize(remembered, kept.kind, key) ??
    (await measuredSize(laying.connection, fittingFor(sizes, kept.kind), kept.kind, panel, args))
  const near = beside === null ? undefined : rects.get(beside)
  await includeAt(laying, workspace.workspace, panel, kept.kind, besideOf(near, [...rects.values()], size))
}

export const placeBehind = async (
  placing: Placing,
  workspace: Workspace,
  laid: Arrangement,
  kept: OfferedPanel,
  wanted: WantedPanel,
) => {
  const held = workspace.panels.map(({ panel }) => panel)
  const tabs = members(laid.tabs, held)
  const panel = await placeWanted(
    { ...placing, seeing: undefined },
    { workspace, placed: laid.panels, tabs },
    kept,
    wanted,
  )
  if (tabs.active !== null && !wanted.claude) await setTabs(placing.laying, workspace.workspace, opened(tabs, panel))
  return panel
}
