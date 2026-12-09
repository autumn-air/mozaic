import { type Camera, frameOf, nearestFree, type PanelSize, type Point, type Rect, toWorld } from "./canvas.ts"

export type DraggedEntry = { readonly path: string; readonly name: string; readonly folder: boolean }

type Offering = { readonly kind: string; readonly panel: { readonly ask: { readonly pick: string | null } | null } }

export const offeredForEntry = <A extends Offering>(offered: Iterable<A>, entry: DraggedEntry): A | undefined =>
  [...offered].find(({ panel }) => panel.ask?.pick === (entry.folder ? "folder" : "file"))

export const panelShowing = (
  panels: readonly { readonly panel: string; readonly kind: string }[],
  keys: ReadonlyMap<string, string>,
  kind: string,
  key: string,
) => panels.find((held) => held.kind === kind && keys.get(held.panel) === key)?.panel

export const worldAt = (camera: Camera, box: { readonly left: number; readonly top: number }, at: Point): Point =>
  toWorld(camera, { x: at.x - box.left, y: at.y - box.top })

export const droppedRect = (world: Point, size: PanelSize, rects: readonly Rect[]): Rect =>
  nearestFree(world, size, rects)

const within = (rect: Rect, at: Point) =>
  at.x >= rect.x && at.x <= rect.x + rect.w && at.y >= rect.y && at.y <= rect.y + rect.h

export const groupAt = (
  world: Point,
  groups: readonly { readonly group: string; readonly panels: readonly string[] }[],
  rects: ReadonlyMap<string, Rect>,
): string | undefined =>
  groups.find(({ panels }) => {
    const frame = frameOf(panels.flatMap((panel) => rects.get(panel) ?? []))
    return frame !== undefined && within(frame, world)
  })?.group
