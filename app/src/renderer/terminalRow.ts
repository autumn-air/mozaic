import type { Item } from "../generated/mozaic_ui.ts"

type Row = { readonly item: Item }

export const headingsOf = (rows: readonly Row[]): readonly (string | null)[] =>
  rows.map(({ item }, at) => {
    const section = item.placing?.section ?? null
    return section !== null && section === (rows[at - 1]?.item.placing?.section ?? null) ? null : section
  })
