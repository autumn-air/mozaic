import { useAtomSet } from "@effect/atom-react"
import { useContext, useEffect, useState } from "react"
import { stoppableAtom } from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { Button } from "./kit/Button.tsx"
import { useMenuCommands } from "./menu.ts"
import { Problem } from "./Problem.tsx"
import { Focused } from "./panel.ts"
import { requested } from "./requests.ts"

export const STOP_COMMAND = "stop"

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
  useMenuCommands((command) => {
    if (focused && command === STOP_COMMAND) send()
  })

  const setStoppable = useAtomSet(stoppableAtom)

  useEffect(() => {
    if (!focused) return
    setStoppable((count) => count + 1)
    return () => setStoppable((count) => count - 1)
  }, [focused, setStoppable])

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
