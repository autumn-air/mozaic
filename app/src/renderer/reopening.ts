import type { Panel } from "../generated/mozaic_ui.ts"
import type { ClosedPanel, Group } from "../generated/mozaic_workspace.ts"
import { overlap, type PanelSize, type Rect } from "./canvas.ts"

export const REOPEN_CLOSED = "reopen-closed"

export const NOTHING_TO_REOPEN = "No closed panel to bring back"

export const folderGone = (folder: string, title: string) =>
  `${folder} is gone, so this ${title.toLowerCase()} opened where a new one would`

export type Showing = { readonly panel: string; readonly kind: string; readonly key: string | null }

export type Return = "same" | "fresh"

export const comesBack = (offered: Pick<Panel, "open" | "busy" | "folder" | "ask"> | undefined): Return | null => {
  if (offered === undefined || offered.open === null) return null
  if (offered.busy === null) return "same"
  return offered.folder !== null && offered.ask === null ? "fresh" : null
}

const showingAgain = (closed: ClosedPanel, open: readonly Showing[]) =>
  open.some(
    ({ panel, kind, key }) => panel === closed.panel || (key !== null && kind === closed.kind && key === closed.key),
  )

export const toReopen = (
  closed: readonly ClosedPanel[],
  open: readonly Showing[],
  onTheWay: ReadonlySet<string>,
  reopenable: (kind: string) => boolean,
) => closed.find((each) => reopenable(each.kind) && !onTheWay.has(each.panel) && !showingAgain(each, open))

export const spotFor = (old: Rect, taken: readonly Rect[], elsewhere: (size: PanelSize) => Rect): Rect =>
  taken.every((rect) => overlap(old, rect) === 0) ? old : elsewhere({ w: old.w, h: old.h })

type Left = Pick<ClosedPanel, "panel" | "group">

export type Rejoining =
  | { readonly join: string }
  | { readonly make: { readonly name: string; readonly color: string; readonly mates: readonly string[] } }

export const rejoining = (
  { panel, group }: Left,
  groups: readonly Group[],
  present: readonly string[],
  now: (before: string) => string,
): Rejoining | null => {
  if (group === null) return null
  const mates = group.panels
    .filter((each) => each !== panel)
    .map(now)
    .filter((each) => present.includes(each))
  const held =
    groups.find((each) => each.group === group.group) ??
    groups.find((each) => each.panels.some((member) => mates.includes(member)))
  if (held !== undefined) return { join: held.group }
  return mates.length === 0 ? null : { make: { name: group.name, color: group.color, mates } }
}
