import { useContext, useEffect, useEffectEvent, useState } from "react"
import type { Connection } from "./connection.ts"
import { stops } from "./keys.ts"
import { Button } from "./kit/Button.tsx"
import { Problem } from "./Problem.tsx"
import { Focused } from "./panel.ts"
import { requested } from "./requests.ts"

type Props = { connection: Connection; stream: string; request: string; payload: string }

export function StopButton({ connection, stream, request, payload }: Props) {
  const [sending, setSending] = useState(false)
  const [problem, setProblem] = useState<string>()
  const send = () => {
    if (sending) return
    setSending(true)
    setProblem(undefined)
    requested({ connection, stream }, request, payload).then((refused) => {
      if (refused === undefined) return
      setProblem(refused)
      setSending(false)
    })
  }

  const focused = useContext(Focused)
  const onKeyDown = useEffectEvent((event: KeyboardEvent) => {
    if (!focused || !stops(event)) return
    event.preventDefault()
    send()
  })

  useEffect(() => {
    addEventListener("keydown", onKeyDown)
    return () => removeEventListener("keydown", onKeyDown)
  }, [])

  return (
    <span className="stop">
      {problem && <Problem text={problem} inline />}
      <Button
        size="small"
        disabled={sending}
        aria-keyshortcuts="Meta+Period"
        onMouseDown={(event) => event.preventDefault()}
        onClick={send}
      >
        {sending ? "Stopping…" : "Stop"}
        {!sending && <span className="shortcut">⌘.</span>}
      </Button>
    </span>
  )
}
