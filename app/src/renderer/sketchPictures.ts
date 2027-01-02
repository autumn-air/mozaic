import { OptionalField } from "@mozaic/wit-json"
import { Schema } from "effect"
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

const PanelWish = Schema.Struct({ panel: Schema.String, width: OptionalField(Schema.Number) })
export type PanelWish = typeof PanelWish.Type

export const decodeWishes = Schema.decodeUnknownSync(Schema.fromJsonString(Schema.Array(PanelWish)))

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

export type Taken = { readonly path: string | null; readonly why: string | null }

const FOUND_WITHIN_MS = 3_000

const LOOK_EVERY_MS = 100

const after = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms))

export const found = async <A>(
  look: () => A | undefined,
  within = FOUND_WITHIN_MS,
  every = LOOK_EVERY_MS,
): Promise<A | undefined> => {
  for (let waited = 0; waited < within; waited += every) {
    const seen = look()
    if (seen !== undefined) return seen
    await after(every)
  }
  return look()
}

const reasonOf = (error: unknown) => (error instanceof Error ? error.message : String(error))

const once = (take: () => Promise<string>): Promise<Taken> =>
  take().then(
    (path) => ({ path, why: null }),
    (error: unknown) => ({ path: null, why: reasonOf(error) }),
  )

export const tried = async (take: () => Promise<string>): Promise<Taken> => {
  const first = await once(take)
  return first.path === null ? once(take) : first
}

export const noPanelYet = (path: string) =>
  `the window has no panel showing ${path}; show it with sketch_show, then ask again`

export const noPanelWith = (panel: string) =>
  `no open panel or sidebar app has the id ${panel}; workspace_list_panels lists the open ones`
