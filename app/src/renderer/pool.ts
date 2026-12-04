import type { NewPanel } from "../generated/mozaic_ui.ts"
import type { Workspace } from "../generated/mozaic_workspace.ts"

type Member = { readonly workspace: string; readonly panels: readonly { readonly panel: string }[] }

export const elsewhere = (workspaces: readonly Member[], workspace: string, panel: string) =>
  workspaces.some((other) => other.workspace !== workspace && other.panels.some((member) => member.panel === panel))

export const ownPanels = <P extends { readonly panel: string }>(
  workspaces: readonly { readonly workspace: string; readonly panels: readonly P[] }[],
  workspace: string,
): readonly P[] =>
  (workspaces.find((each) => each.workspace === workspace)?.panels ?? []).filter(
    ({ panel }) => !elsewhere(workspaces, workspace, panel),
  )

export type About = { readonly cwd: string | null; readonly key: string | null; readonly name: string | null }

export type Pooled = { readonly panel: string; readonly kind: string; readonly owners: readonly Workspace[] }

export const pooled = (workspaces: readonly Workspace[]): readonly Pooled[] => {
  const found = new Map<string, Pooled>()
  for (const workspace of workspaces) {
    for (const { panel, kind } of workspace.panels) {
      found.set(panel, { panel, kind, owners: [...(found.get(panel)?.owners ?? []), workspace] })
    }
  }
  return [...found.values()]
}

export type Includable = {
  readonly shared: readonly Pooled[]
  readonly byWorkspace: readonly { readonly workspace: Workspace; readonly panels: readonly Pooled[] }[]
}

export const includable = (
  workspaces: readonly Workspace[],
  here: string,
  matches: (panel: Pooled) => boolean,
): Includable => {
  const outside = pooled(workspaces).filter(
    (each) => !each.owners.some((owner) => owner.workspace === here) && matches(each),
  )
  const onlyIn = (workspace: string) =>
    outside.filter(({ owners }) => owners.length === 1 && owners[0]?.workspace === workspace)
  return {
    shared: outside.filter(({ owners }) => owners.length > 1),
    byWorkspace: workspaces
      .filter(({ workspace }) => workspace !== here)
      .map((workspace) => ({ workspace, panels: onlyIn(workspace.workspace) }))
      .filter(({ panels }) => panels.length > 0),
  }
}

export type Adding =
  | { readonly kind: "new" }
  | { readonly kind: "pick" }
  | { readonly kind: "here"; readonly panel: string }
  | { readonly kind: "include"; readonly panel: Pooled }

export const adding = (
  policy: NewPanel,
  workspaces: readonly Workspace[],
  here: string,
  kind: string,
  same: (panel: Pooled) => boolean,
): Adding => {
  const matching = pooled(workspaces).filter((each) => each.kind === kind && same(each))
  const isHere = (each: Pooled) => each.owners.some((owner) => owner.workspace === here)
  const mine = matching.find(isHere)
  const others = matching.filter((each) => !isHere(each))
  if (policy === "oneShared") {
    if (mine) return { kind: "here", panel: mine.panel }
    const shared = others[0]
    return shared ? { kind: "include", panel: shared } : { kind: "new" }
  }
  return policy === "newOrExisting" && others.length > 0 ? { kind: "pick" } : { kind: "new" }
}
