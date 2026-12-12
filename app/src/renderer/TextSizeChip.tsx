import { useAtomValue } from "@effect/atom-react"
import { AsyncResult } from "effect/reactivity"
import { connectionAtom } from "./atoms.ts"
import { tip } from "./kit/tip.ts"
import { scaleText } from "./panels.ts"
import { useOwnTextScale, useTextScope } from "./panelsKept.ts"
import { percentOf } from "./textSize.ts"

export function TextSizeChip({ panel }: { panel: string }) {
  const scale = useOwnTextScale(panel)
  const scope = useTextScope(panel)
  const connection = useAtomValue(connectionAtom)
  if (scale === 1) return null
  const size = percentOf(scale)
  return (
    <button
      type="button"
      className="text-size-chip hover-only"
      aria-label={`Text size ${size}, reset to 100%`}
      {...tip(`Text size ${size}. Click to reset (⌘0)`)}
      onClick={() => AsyncResult.isSuccess(connection) && void scaleText(connection.value, scope, 1)}
    >
      {size}
    </button>
  )
}
