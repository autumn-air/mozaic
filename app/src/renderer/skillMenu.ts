import type { MenuEntry, MenuGroup } from "../generated/mozaic_ui.ts"

export type MenuRow = { readonly entry: MenuEntry; readonly at: number }

export type MenuSection = { readonly group: MenuGroup; readonly rows: readonly MenuRow[] }

export type Chosen = { readonly text: string; readonly hint: string | null }

export const menuWanted = (text: string) => /^\/\S*$/.test(text)

export const sectioned = (groups: readonly MenuGroup[]): readonly MenuSection[] => {
  let at = 0
  return groups.map((group) => ({ group, rows: group.entries.map((entry) => ({ entry, at: at++ })) }))
}

export const entryAt = (groups: readonly MenuGroup[], at: number): MenuEntry | undefined =>
  groups.flatMap((group) => group.entries)[at]

export const entryCount = (groups: readonly MenuGroup[]) => groups.reduce((sum, group) => sum + group.entries.length, 0)

export const stepped = (at: number, step: 1 | -1, count: number) => (count === 0 ? 0 : (at + step + count) % count)

export const chosen = (entry: MenuEntry): Chosen => ({ text: `${entry.name} `, hint: entry.hint })

export const hintAfter = (text: string, last: Chosen | undefined) =>
  last !== undefined && last.hint !== null && last.text === text ? last.hint : null
