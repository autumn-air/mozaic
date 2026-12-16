import { useEffect, useRef, useState } from "react"
import type { Connection } from "./connection.ts"
import { Problem } from "./Problem.tsx"
import { homeless, problemOf } from "./problems.ts"

type Shown = { readonly id: number; readonly text: string }

const home = new URLSearchParams(location.search).get("home") ?? ""

export function Problems({ connection, stream }: { connection: Connection; stream: string }) {
  const [shown, setShown] = useState<readonly Shown[]>([])
  const next = useRef(0)

  useEffect(
    () =>
      connection.listen((message) => {
        const text = problemOf(message, stream)
        if (text === undefined) return
        const id = next.current++
        setShown((current) => (current.some((problem) => problem.text === text) ? current : [...current, { id, text }]))
      }),
    [connection, stream],
  )

  return shown.map(({ id, text }) => (
    <Problem
      key={id}
      text={homeless(text, home)}
      onClose={() => setShown((current) => current.filter((problem) => problem.id !== id))}
    />
  ))
}
