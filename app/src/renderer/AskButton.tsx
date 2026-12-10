import { useState } from "react"
import { Button, type Emphasis } from "./kit/Button.tsx"
import { inputClass } from "./kit/Field.tsx"
import { NameField } from "./NameField.tsx"

type Props = {
  label: string
  placeholder: string
  emphasis?: Emphasis
  busy?: boolean
  lines?: boolean
  onSend: (text: string) => Promise<boolean>
}

export const BUSY = "Working…"

export function AskButton({ label, placeholder, emphasis = "secondary", busy = false, lines = false, onSend }: Props) {
  const [asking, setAsking] = useState(false)
  const [text, setText] = useState("")

  const send = (typed: string) => {
    setAsking(false)
    setText("")
    onSend(typed).then((sent) => {
      if (sent) return
      setText(typed)
      setAsking(true)
    })
  }

  if (!asking) {
    return (
      <Button emphasis={emphasis} size="small" disabled={busy} aria-busy={busy} onClick={() => setAsking(true)}>
        {busy ? BUSY : label}
      </Button>
    )
  }
  return (
    <NameField
      initial={text}
      placeholder={placeholder}
      className={lines ? "ask-lines" : inputClass("short", true)}
      lines={lines}
      asking
      onDone={send}
      onCancel={() => setAsking(false)}
    />
  )
}
