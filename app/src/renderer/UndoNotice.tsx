import { useEffect, useEffectEvent, useRef, useState } from "react"
import type { Undo } from "../generated/mozaic_ui.ts"
import type { Connection } from "./connection.ts"
import { Button } from "./kit/Button.tsx"
import { requested } from "./requests.ts"
import { lifeOf } from "./undo.ts"

type Props = {
  connection: Connection
  stream: string
  undo: Undo
  onGone: () => void
}

const useExpiry = (life: number, paused: boolean, onEnd: () => void) => {
  const left = useRef(life)
  const end = useEffectEvent(onEnd)
  useEffect(() => {
    if (paused) return
    const began = Date.now()
    const timer = setTimeout(end, left.current)
    return () => {
      clearTimeout(timer)
      left.current -= Date.now() - began
    }
  }, [paused])
}

export function UndoNotice({ connection, stream, undo, onGone }: Props) {
  const [pointed, setPointed] = useState(false)
  const [focused, setFocused] = useState(false)
  const [sending, setSending] = useState(false)
  const [problem, setProblem] = useState<string>()
  useExpiry(lifeOf(undo), pointed || focused || sending || problem !== undefined, onGone)
  const send = () => {
    setSending(true)
    requested({ connection, stream }, undo.request, undo.payload).then((failed) => {
      if (failed === undefined) return onGone()
      setSending(false)
      setProblem(failed)
    })
  }
  return (
    <div
      className="kit-undo"
      role="status"
      onPointerEnter={() => setPointed(true)}
      onPointerLeave={() => setPointed(false)}
      onFocus={() => setFocused(true)}
      onBlur={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget)) setFocused(false)
      }}
    >
      <span className="kit-undo-said">{problem ?? undo.label}</span>
      <Button emphasis="quiet" size="small" className="kit-undo-button" disabled={sending} onClick={send}>
        Undo
      </Button>
      <button type="button" className="kit-undo-close" aria-label="Dismiss" onClick={onGone}>
        ×
      </button>
    </div>
  )
}
