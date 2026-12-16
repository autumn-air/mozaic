import { useAtomValue } from "@effect/atom-react"
import { useEffect, useEffectEvent } from "react"
import type { Signal } from "../generated/mozaic_attention.ts"
import { answer, focusedPanelAtom, keysAtom, panelKindsAtom, signalsAtom } from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { ATTENTION, ATTENTION_DISMISS } from "./hosts.ts"
import { requested } from "./requests.ts"
import { seenSignal } from "./seenSignals.ts"

const NO_SIGNALS: readonly Signal[] = []

export function useSeenSignals(connection: Connection) {
  const focused = useAtomValue(focusedPanelAtom)
  const kinds = useAtomValue(panelKindsAtom)
  const keys = useAtomValue(keysAtom)
  const signals = answer(useAtomValue(signalsAtom)) ?? NO_SIGNALS

  const onFocus = useEffectEvent((panel: string) => {
    const seen = seenSignal(kinds.get(panel), keys.get(panel), signals)
    if (seen !== null) void requested({ connection, stream: ATTENTION }, ATTENTION_DISMISS, JSON.stringify(seen))
  })

  useEffect(() => {
    if (focused !== null) onFocus(focused)
  }, [focused])
}
