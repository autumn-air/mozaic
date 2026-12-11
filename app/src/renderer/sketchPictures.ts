import { SKETCH } from "./kinds.ts"

export const NARROW_WIDTH = 280

export const panelsShowing = (
  path: string,
  keys: ReadonlyMap<string, string>,
  kinds: ReadonlyMap<string, string>,
): readonly string[] =>
  [...keys].flatMap(([panel, key]) => (key === path && kinds.get(panel) === SKETCH ? [panel] : []))

export const newlyWanted = (taking: ReadonlySet<string>, wanted: readonly string[]) =>
  wanted.filter((path) => !taking.has(path))
