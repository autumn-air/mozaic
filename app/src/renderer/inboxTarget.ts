import type { Signal } from "../generated/mozaic_attention.ts"
import type { Action } from "../generated/mozaic_ui.ts"
import { SKETCH } from "./kinds.ts"
import { windowRequestOf } from "./windowRequests.ts"

export const OPEN = "Open"

export type Held = {
  readonly kinds: ReadonlyMap<string, string>
  readonly keys: ReadonlyMap<string, string>
}

const signalOf = (open: Action, signals: readonly Signal[]) =>
  signals.find(({ actions }) =>
    actions.some(
      (action) => action.label === OPEN && action.request === open.request && action.payload === open.payload,
    ),
  )

const sketchOf = (signal: Signal, held: Held) =>
  signal.source === SKETCH
    ? [...held.kinds].find(([panel, kind]) => kind === SKETCH && held.keys.get(panel) === signal.key)?.[0]
    : undefined

export const panelToGoTo = (open: Action | null, signals: readonly Signal[], held: Held): string | null => {
  if (open === null || windowRequestOf(open.request, open.payload) !== null) return null
  const signal = signalOf(open, signals)
  if (signal === undefined) return null
  const own = sketchOf(signal, held)
  if (own !== undefined) return own
  return signal.panel !== null && held.kinds.has(signal.panel) ? signal.panel : null
}
