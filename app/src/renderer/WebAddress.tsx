import { type KeyboardEvent, useEffect, useId, useRef, useState } from "react"
import { tip } from "./kit/tip.ts"

const HINT = "Return goes there. Esc puts the old address back."

type Props = { url: string; go: ((typed: string) => Promise<string | null>) | null }

const selected = (field: HTMLInputElement | null) => {
  field?.focus()
  field?.select()
}

export function WebAddress({ url, go }: Props) {
  const [draft, setDraft] = useState<string | null>(null)
  const [problem, setProblem] = useState<string | null>(null)
  const shownAs = useRef<HTMLButtonElement>(null)
  const returning = useRef(false)
  const editing = draft !== null
  const note = useId()

  useEffect(() => {
    if (editing || !returning.current) return
    returning.current = false
    shownAs.current?.focus()
  }, [editing])

  const closed = (refocus: boolean) => {
    returning.current = refocus
    setDraft(null)
    setProblem(null)
  }

  const sent = async (typed: string, send: NonNullable<Props["go"]>) => {
    const refused = await send(typed)
    if (refused === null) closed(true)
    else setProblem(refused)
  }

  if (go === null)
    return (
      <span className="web-address" {...tip(url)}>
        {url}
      </span>
    )
  if (draft === null)
    return (
      <button
        ref={shownAs}
        type="button"
        className="web-address"
        aria-label={`Edit address ${url}`}
        {...tip(url)}
        onClick={() => setDraft(url)}
      >
        {url}
      </button>
    )

  const keyed = (event: KeyboardEvent) => {
    if (event.key !== "Enter" && event.key !== "Escape") return
    event.preventDefault()
    event.stopPropagation()
    if (event.key === "Escape") closed(true)
    else void sent(draft, go)
  }

  return (
    <>
      <input
        ref={selected}
        className="web-address-field"
        type="text"
        aria-label="Address"
        aria-describedby={note}
        spellCheck={false}
        autoComplete="off"
        value={draft}
        onChange={(event) => {
          setDraft(event.target.value)
          setProblem(null)
        }}
        onKeyDown={keyed}
        onBlur={() => closed(false)}
      />
      {problem === null ? (
        <span key="hint" id={note} className="web-address-note">
          {HINT}
        </span>
      ) : (
        <span key="problem" id={note} className="web-address-note" role="alert">
          {problem}
        </span>
      )}
    </>
  )
}
