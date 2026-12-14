import type { CSSProperties } from "react"

export const SWATCHES = ["red", "orange", "yellow", "green", "teal", "cyan", "blue", "purple", "pink"]

export const swatchOf = (color: string | null | undefined) => (color != null && SWATCHES.includes(color) ? color : null)

export const tinted = (swatch: string | null): CSSProperties =>
  swatch === null ? {} : ({ "--tint": `var(--${swatch})` } as CSSProperties)

export type Colored = { readonly key: string; readonly color: string }

export const assigned = (
  items: readonly Colored[],
  swatches: readonly string[],
  avoid: string | null = null,
): ReadonlyMap<string, string> => {
  const offered = swatches.filter((swatch) => swatch !== avoid)
  const choices = offered.length > 0 ? offered : swatches
  const colors = new Map(items.flatMap(({ key, color }) => (swatches.includes(color) ? [[key, color] as const] : [])))
  const used = new Map(choices.map((swatch) => [swatch, 0]))
  for (const color of colors.values()) used.set(color, (used.get(color) ?? 0) + 1)
  for (const { key } of items) {
    if (colors.has(key)) continue
    const least = choices.reduce<string | undefined>(
      (best, swatch) => (best === undefined || (used.get(swatch) ?? 0) < (used.get(best) ?? 0) ? swatch : best),
      undefined,
    )
    if (least === undefined) continue
    colors.set(key, least)
    used.set(least, (used.get(least) ?? 0) + 1)
  }
  return colors
}
