import { useEffect, useRef, useState } from "react"
import { saver } from "./saver.ts"

type Props = {
  label: string
  placeholder: string
  lines: number
  initial: string
  onKeep: (text: string) => Promise<boolean>
}

export function OpenAsk({ label, placeholder, lines, initial, onKeep }: Props) {
  const [text, setText] = useState(initial)
  const keep = useRef(onKeep)
  keep.current = onKeep
  const keeper = useRef(saver(initial, (typed) => keep.current(typed)))
  useEffect(() => {
    const current = keeper.current
    return () => current.flush()
  }, [])
  const typed = (value: string) => {
    setText(value)
    keeper.current.typed(value)
  }
  return (
    <label className="kit-open-ask">
      <span className="kit-open-ask-label">{label}</span>
      <textarea
        className="kit-open-ask-field"
        rows={lines}
        value={text}
        placeholder={placeholder}
        onChange={(event) => typed(event.currentTarget.value)}
        onBlur={() => keeper.current.flush()}
        onPointerDown={(event) => event.stopPropagation()}
      />
    </label>
  )
}
