import { type ChangeEvent, type KeyboardEvent, useContext, useEffect, useRef, useState } from "react"
import { MarkdownView } from "./KitProse.tsx"
import { Focused } from "./panel.ts"
import { saver } from "./saver.ts"

type Props = {
  label: string
  placeholder: string
  lines: number
  initial: string
  draft?: boolean
  onKeep: (text: string) => Promise<boolean>
}

export const EDIT_HINT = "Click to edit"

export function OpenAsk({ label, placeholder, lines, initial, draft = false, onKeep }: Props) {
  const [text, setText] = useState(initial)
  const [editing, setEditing] = useState(!draft)
  const before = useRef(initial)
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
  const field = useRef<HTMLTextAreaElement>(null)
  useEffect(() => {
    if (draft && editing) field.current?.focus()
  }, [draft, editing])
  const line = useRef<HTMLInputElement>(null)
  const focused = useContext(Focused)
  useEffect(() => {
    if (focused) line.current?.focus({ preventScroll: true })
  }, [focused])
  const sendOnEnter = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key !== "Enter" || event.nativeEvent.isComposing) return
    event.preventDefault()
    keeper.current.again()
  }
  const begin = () => {
    before.current = text
    setEditing(true)
  }
  const undo = () => {
    setText(before.current)
    keeper.current.revert(before.current)
    setEditing(false)
  }
  const leave = () => {
    keeper.current.flush()
    if (draft) setEditing(false)
  }
  if (!editing)
    return (
      <div className="kit-open-ask">
        <span className="kit-open-ask-label">{label}</span>
        <button
          type="button"
          className="kit-draft"
          data-draft
          data-tip={EDIT_HINT}
          aria-label={`${label}: ${text}. ${EDIT_HINT}`}
          onClick={() => begin()}
        >
          <MarkdownView text={text} />
          <span className="kit-draft-hint">{EDIT_HINT}</span>
        </button>
      </div>
    )
  if (lines === 1 && !draft)
    return (
      <label className="kit-open-ask">
        <span className="kit-open-ask-label">{label}</span>
        <input
          ref={line}
          className="kit-open-ask-field"
          value={text}
          placeholder={placeholder}
          onChange={(event: ChangeEvent<HTMLInputElement>) => typed(event.currentTarget.value)}
          onBlur={leave}
          onKeyDown={sendOnEnter}
          onPointerDown={(event) => event.stopPropagation()}
        />
      </label>
    )
  return (
    <label className="kit-open-ask">
      <span className="kit-open-ask-label">{label}</span>
      <textarea
        className="kit-open-ask-field"
        rows={lines}
        value={text}
        placeholder={placeholder}
        ref={field}
        onChange={(event) => typed(event.currentTarget.value)}
        onBlur={leave}
        onKeyDown={(event) => {
          if (draft && event.key === "Escape") {
            event.preventDefault()
            event.stopPropagation()
            undo()
          }
        }}
        onPointerDown={(event) => event.stopPropagation()}
      />
    </label>
  )
}
