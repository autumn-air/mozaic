import { Option } from "effect"
import { AsyncResult } from "effect/reactivity"
import { useEffect, useState } from "react"

export const useHeld = <A>(result: AsyncResult.AsyncResult<A, unknown>): A | undefined => {
  const current = Option.getOrUndefined(AsyncResult.value(result))
  const [held, setHeld] = useState(current)
  useEffect(() => {
    if (current !== undefined) setHeld(current)
  }, [current])
  return current ?? held
}
