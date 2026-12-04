import { toJson } from "@mozaic/wit-json"
import { Schema } from "effect"
import { Here, type NearbyPanel } from "../generated/mozaic_ui.ts"
import type { Workspace } from "../generated/mozaic_workspace.ts"
import type { About } from "./pool.ts"

export type Around = {
  readonly abouts: ReadonlyMap<string, About>
  readonly front: readonly string[]
  readonly titleOf: (kind: string, about: About | undefined) => string
}

export const frontOf = (
  panels: readonly { readonly panel: string; readonly kind: string }[],
  front: readonly string[],
  kind: string,
): string | null => {
  const kept = panels.filter((each) => each.kind === kind)
  return (kept.find(({ panel }) => front.includes(panel)) ?? kept[0])?.panel ?? null
}

export const nearby = (workspace: Workspace | undefined, { abouts, front, titleOf }: Around): readonly NearbyPanel[] =>
  (workspace?.panels ?? []).map(({ panel, kind }) => ({
    panel,
    kind,
    title: titleOf(kind, abouts.get(panel)),
    folder: abouts.get(panel)?.cwd ?? null,
    front: front.includes(panel),
  }))

export const hereOf = (
  workspace: Workspace | undefined,
  around: Around,
  chosen: string | null,
  home: string,
): Here => ({
  workspace: workspace?.workspace ?? null,
  panels: nearby(workspace, around),
  chosen,
  home,
  folders: workspace?.folders ?? null,
})

const encodeArgs = Schema.encodeSync(Schema.Struct({ here: Here }))

export const encodeHere = (here: Here) => toJson(encodeArgs({ here }))
