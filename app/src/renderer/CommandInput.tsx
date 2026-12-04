import { useAtom } from "@effect/atom-react"
import { type KeyboardEvent, useContext, useEffect, useRef } from "react"
import { type Ran, unsentAtom } from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { Focused } from "./panel.ts"
import { ranAs } from "./scratch.ts"

type Props = { connection: Connection; stream: string; ran: Ran; onShell: () => void }

export function CommandInput({ connection, stream, ran, onShell }: Props) {
  const [text, setText] = useAtom(unsentAtom(stream))
  const field = useRef<HTMLInputElement>(null)
  const focused = useContext(Focused)

  useEffect(() => {
    if (focused) field.current?.focus({ preventScroll: true })
  }, [focused])

  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === "Escape" || (event.key === "Backspace" && text === "")) {
      event.preventDefault()
      setText("")
      onShell()
    }
    if (event.key === "Enter" && text.trim() !== "") {
      event.preventDefault()
      connection.send({ _tag: "text", strm: stream, text: `${ranAs(ran.command, text.trim())}\r`, paste: false })
      setText("")
    }
  }

  return (
    <div className="search-input command-input">
      <span className="at search-at">{ran.name}</span>
      <input
        ref={field}
        aria-label={ran.name}
        placeholder={`${ran.example ?? ""} · ⏎ send, ⌫ for the shell`}
        value={text}
        onChange={(event) => setText(event.currentTarget.value)}
        onKeyDown={onKeyDown}
      />
    </div>
  )
}
