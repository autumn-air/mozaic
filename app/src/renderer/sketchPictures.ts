import { APP_PANEL } from "./apps.ts"
import { APP, SKETCH } from "./kinds.ts"

export const NARROW_WIDTH = 280

export const panelsShowing = (
  path: string,
  keys: ReadonlyMap<string, string>,
  kinds: ReadonlyMap<string, string>,
): readonly string[] =>
  [...keys].flatMap(([panel, key]) => (key === path && kinds.get(panel) === SKETCH ? [panel] : []))

export const newlyWanted = (taking: ReadonlySet<string>, wanted: readonly string[]) =>
  wanted.filter((path) => !taking.has(path))

export type PanelWish = { readonly panel: string; readonly width: number | null }

export const SHOWN_WIDTH = 560

export const SHOWN_HEIGHT = 800

export const wishKey = ({ panel, width }: PanelWish) => `${panel}\n${width ?? ""}`

export const newWishes = (taking: ReadonlySet<string>, wanted: readonly PanelWish[]) =>
  wanted.filter((wish) => !taking.has(wishKey(wish)))

export const kindOfWanted = (panel: string, kinds: ReadonlyMap<string, string>): string | undefined =>
  panel.startsWith(APP_PANEL) ? APP : kinds.get(panel)

export const hiddenSizeOf = (wish: PanelWish, shown: { readonly width: number; readonly height: number } | null) => ({
  width: wish.width ?? shown?.width ?? SHOWN_WIDTH,
  height: shown?.height ?? SHOWN_HEIGHT,
})
