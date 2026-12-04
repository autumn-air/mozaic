import type { Tone } from "../generated/mozaic_ui.ts"
import type { Workspace } from "../generated/mozaic_workspace.ts"

const WORST_FIRST: readonly (Tone | null)[] = ["bad", "warn", "info", "ok", "idle", null]

export const toneRank = (tone: Tone | null) => WORST_FIRST.indexOf(tone)

export const holding =
  (panel: string | null, workspace: string | null = null) =>
  (each: Workspace) =>
    each.workspace === workspace || (panel !== null && each.panels.some((held) => held.panel === panel))

export const heldElsewhere = (
  workspaces: readonly Workspace[],
  current: string | null,
  panel: string | null,
  workspace: string | null = null,
) => {
  const owners = workspaces.filter(holding(panel, workspace))
  return owners.some((owner) => owner.workspace === current) ? undefined : owners[0]
}

export const showingInFront = (panel: string | null, front: readonly string[]) =>
  panel !== null && front.includes(panel)

export type Grouped<T> = { readonly workspace: Workspace | null; readonly items: readonly T[] }

const worst = <T>(items: readonly T[], rank: (item: T) => number) => Math.min(...items.map(rank))

export const byWorkspace = <T>(
  items: readonly T[],
  placeOf: (item: T) => { readonly panel: string | null; readonly workspace?: string | null },
  workspaces: readonly Workspace[],
  current: string | null,
  rank: (item: T) => number = () => 0,
): readonly Grouped<T>[] => {
  const held = (item: T) => {
    const { panel, workspace } = placeOf(item)
    return holding(panel, workspace ?? null)
  }
  const first = (workspace: Workspace) => (workspace.workspace === current ? 0 : 1)
  const groups = [...workspaces]
    .sort((one, other) => first(one) - first(other))
    .map((workspace) => ({ workspace, items: items.filter((item) => held(item)(workspace)) }))
    .filter(({ items }) => items.length > 0)
  const elsewhere = items.filter((item) => !workspaces.some(held(item)))
  if (elsewhere.length === 0) return groups
  const leads = groups.every((group) => worst(elsewhere, rank) < worst(group.items, rank))
  const rest = { workspace: null, items: elsewhere }
  return leads ? [rest, ...groups] : [...groups, rest]
}

export type InGroup<T> = { readonly group: string | null; readonly items: readonly T[] }

export const byGroup = <T>(items: readonly T[], groupOf: (item: T) => string | null): readonly InGroup<T>[] => {
  const groups: { group: string | null; items: T[] }[] = []
  for (const item of items) {
    const group = groupOf(item)
    const found = groups.find((each) => each.group === group)
    if (found) found.items.push(item)
    else groups.push({ group, items: [item] })
  }
  return groups
}
