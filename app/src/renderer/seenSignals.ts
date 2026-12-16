import type { Signal } from "../generated/mozaic_attention.ts"
import { SKETCH } from "./kinds.ts"

export type Seen = { readonly source: string; readonly key: string }

export const seenSignal = (
  kind: string | undefined,
  key: string | undefined,
  signals: readonly Signal[],
): Seen | null => {
  if (kind !== SKETCH || key === undefined) return null
  const found = signals.find((signal) => signal.source === SKETCH && signal.key === key)
  return found === undefined ? null : { source: found.source, key: found.key }
}
