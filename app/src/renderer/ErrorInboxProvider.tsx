import { useAtomValue } from "@effect/atom-react"
import { type ReactNode, useEffect, useMemo, useRef } from "react"
import type { Signal } from "../generated/mozaic_attention.ts"
import { answer, signalsAtom } from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { ErrorInboxContext, inboxOf, staleErrorKeys } from "./errorInbox.ts"
import { ATTENTION, ATTENTION_CLEAR } from "./hosts.ts"
import { requested } from "./requests.ts"

export function ErrorInboxProvider({ connection, children }: { connection: Connection; children: ReactNode }) {
  const inbox = useMemo(() => inboxOf(connection), [connection])
  const signals: readonly Signal[] | undefined = answer(useAtomValue(signalsAtom))
  const swept = useRef(false)

  useEffect(() => {
    if (signals === undefined || swept.current) return
    swept.current = true
    for (const key of staleErrorKeys(signals, inbox.live))
      void requested({ connection, stream: ATTENTION }, ATTENTION_CLEAR, JSON.stringify({ key }))
  }, [signals, inbox, connection])

  return <ErrorInboxContext.Provider value={inbox}>{children}</ErrorInboxContext.Provider>
}
