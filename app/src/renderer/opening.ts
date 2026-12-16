import type { OpeningPanels, PanelOpening } from "../generated/mozaic_canvas.ts"

import { SKETCH, WEB } from "./kinds.ts"

export type OpeningKind = keyof OpeningPanels

export const DEFAULT_OPENING: OpeningPanels = {
  files: "replace",
  definitions: "peek",
  references: "peek",
  sketches: "beside",
  webPages: "beside",
}

export const openingOfKind = (settings: OpeningPanels, kind: string): PanelOpening | undefined =>
  kind === SKETCH ? settings.sketches : kind === WEB ? settings.webPages : undefined

export const otherWay = (how: PanelOpening): PanelOpening => (how === "beside" ? "replace" : "beside")

export const howOpens = (setting: PanelOpening, other: boolean): PanelOpening => (other ? otherWay(setting) : setting)

export const openedHow = (settings: OpeningPanels, kind: OpeningKind, other: boolean): PanelOpening =>
  howOpens(settings[kind], other)

export const otherKey = (event: { readonly metaKey: boolean; readonly altKey: boolean }, kind: OpeningKind) =>
  kind === "definitions" ? event.metaKey && event.altKey : event.metaKey
