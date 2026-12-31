import type { Action } from "../generated/mozaic_ui.ts"
import { ASK_ABOUT_COMMAND } from "./hosts.ts"
import { windowRequestOf } from "./windowRequests.ts"

export const DISMISS = "Dismiss"

export const closedPanelOf = (open: Action | null, workspaces: readonly { panels: readonly { panel: string }[] }[]) => {
  if (open === null || workspaces.length === 0) return null
  const wanted = windowRequestOf(open.request, open.payload)
  if (wanted === null || wanted.kind !== "panel") return null
  const held = workspaces.some(({ panels }) => panels.some(({ panel }) => panel === wanted.panel))
  return held ? null : wanted.panel
}

export const dismissalOf = (actions: readonly Action[]) => actions.find(({ label }) => label === DISMISS) ?? null

export const offeredOn = (actions: readonly Action[], closed: boolean) =>
  closed ? actions.filter(({ request }) => request !== ASK_ABOUT_COMMAND) : actions
