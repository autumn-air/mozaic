export const SKELETON_AFTER = 300

const FIRST = ["40%", "55%", "35%", "48%"]
const SECOND = ["85%", "70%", "90%", "64%"]

export type SkeletonRow = { readonly key: number; readonly first: string; readonly second: string }

export const skeletonRows = (count: number): readonly SkeletonRow[] =>
  Array.from({ length: Math.max(0, count) }, (_, key) => ({
    key,
    first: FIRST[key % FIRST.length] ?? "40%",
    second: SECOND[key % SECOND.length] ?? "85%",
  }))

export const loadingLabel = (name: string | null | undefined) =>
  name === null || name === undefined || name.trim() === "" ? "Loading…" : `Loading ${name}…`
