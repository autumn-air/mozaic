import { type KeyboardEvent, useEffect, useRef, useState } from "react"
import { useReturnsFocus } from "./focus.ts"

type Props = {
  initial: string
  placeholder?: string
  className?: string
  asking?: boolean
  onDone: (text: string) => void
  onCancel: () => void
}

export function NameField({
  initial,
  placeholder = "Name",
  className = "name-field",
  asking = false,
  onDone,
  onCancel,
}: Props) {
  const [name, setName] = useState(initial)
  const field = useRef<HTMLInputElement>(null)
  const finished = useRef(false)
  useReturnsFocus()
  useEffect(() => {
    field.current?.focus({ preventScroll: true })
    field.current?.select()
  }, [])
  const finish = (then: () => void) => {
    if (finished.current) return
    finished.current = true
    then()
  }
  const done = () => {
    const typed = name.trim()
    if (typed === "" && asking) return
    if (typed === "" || (!asking && name === initial)) return finish(onCancel)
    finish(() => onDone(typed))
  }
  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === "Enter") done()
    if (event.key === "Escape") finish(onCancel)
  }
  return (
    <input
      ref={field}
      className={className}
      style={asking ? { width: `${Math.max(placeholder.length, name.length) + 4}ch` } : undefined}
      aria-label={placeholder}
      placeholder={placeholder}
      value={name}
      onChange={(event) => setName(event.currentTarget.value)}
      onPointerDown={(event) => event.stopPropagation()}
      onKeyDown={onKeyDown}
      onBlur={() => (asking ? finish(onCancel) : done())}
    />
  )
}
