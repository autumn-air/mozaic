import { useEffect, useRef } from "react"
import type { Action, Bulk } from "../generated/mozaic_ui.ts"
import { lookOf } from "./actionLook.tsx"
import { Button } from "./kit/Button.tsx"
import { argued } from "./requests.ts"
import type { Ticking } from "./useTicking.ts"

type Props = {
  bulk: Bulk
  ticking: Ticking
  onSend: (action: Action) => unknown
  onSent?: (() => void) | undefined
  focused?: boolean
}

export const bulkSent = (action: Action, field: string, keys: readonly string[]): Action => ({
  ...action,
  payload: argued(action.payload, JSON.stringify({ [field]: keys })),
})

export function BulkBar({ bulk, ticking, onSend, onSent, focused = false }: Props) {
  const all = useRef<HTMLInputElement>(null)
  const count = ticking.keys.length
  useEffect(() => {
    if (all.current) all.current.indeterminate = ticking.state === "some"
  }, [ticking.state])
  useEffect(() => {
    if (focused) all.current?.focus()
  }, [focused])
  const send = async (action: Action) => {
    if ((await onSend(bulkSent(action, bulk.field, ticking.keys))) !== true) return
    ticking.clear()
    onSent?.()
  }
  return (
    <div className="kit-bulk" data-ticked={count > 0 || undefined}>
      <input
        ref={all}
        type="checkbox"
        className="kit-tick"
        aria-label="Select all"
        checked={ticking.state === "all"}
        onChange={ticking.toggleAll}
      />
      <span className="kit-bulk-count" role="status">
        {count === 0 ? "Select all" : `${count} selected`}
      </span>
      {count > 0 && (
        <span className="kit-bulk-actions">
          {bulk.actions.map((action) => (
            <Button key={action.label} {...lookOf(action, "secondary")} size="small" onClick={() => send(action)}>
              {action.label}
            </Button>
          ))}
          <Button emphasis="quiet" size="small" onClick={ticking.clear}>
            Clear
          </Button>
        </span>
      )}
    </div>
  )
}
