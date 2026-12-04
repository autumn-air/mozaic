import { useEffect, useRef, useState } from "react"
import type { Connection } from "./connection.ts"
import { firstLine, homeless, problemOf } from "./problems.ts"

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

  return shown.map(({ id, text }) => {
    const { first, rest } = firstLine(homeless(text, home))
    return (
      <div key={id} className="problem">
        <p className="divider">
          {first} ·
          <button type="button" onClick={() => setShown((current) => current.filter((problem) => problem.id !== id))}>
            Dismiss
          </button>
        </p>
        {rest && <pre>{rest}</pre>}
      </div>
    )
  })
}
