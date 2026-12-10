import type { KeyboardEvent } from "react"
import { useDraft } from "./draft.ts"
import { atEnd, type Bounds, stepped, typedNumber } from "./steps.ts"

type Props = {
  label: string
  value: number
  bounds: Bounds
  suffix?: string
  onChange: (value: number) => void
}

export function Stepper({ label, value, bounds, suffix, onChange }: Props) {
  const { text, edit, settle } = useDraft(String(value))
  const shown = typedNumber(bounds, text) ?? value

  const commit = (next: number) => {
    settle(String(next))
    if (next !== value) onChange(next)
  }

  const typedIn = () => {
    const typed = typedNumber(bounds, text)
    if (typed === null) settle(String(value))
    else commit(typed)
  }

  const step = (by: 1 | -1) => commit(stepped(bounds, shown, by))

  const keyed = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === "Enter") typedIn()
    if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return
    event.preventDefault()
    step(event.key === "ArrowUp" ? 1 : -1)
  }

  return (
    <span className="kit-stepper">
      <button
        type="button"
        className="kit-stepper-step"
        tabIndex={-1}
        aria-label={`Less ${label}`}
        disabled={atEnd(bounds, shown, -1)}
        onClick={() => step(-1)}
      >
        −
      </button>
      <span className="kit-stepper-value">
        <input
          className="kit-stepper-field"
          role="spinbutton"
          aria-label={label}
          aria-valuenow={shown}
          aria-valuemin={bounds.min ?? undefined}
          aria-valuemax={bounds.max ?? undefined}
          inputMode="numeric"
          size={Math.max(2, text.length)}
          value={text}
          onChange={(event) => edit(event.currentTarget.value)}
          onBlur={typedIn}
          onKeyDown={keyed}
        />
        {suffix && <small className="kit-stepper-suffix">{suffix}</small>}
      </span>
      <button
        type="button"
        className="kit-stepper-step"
        tabIndex={-1}
        aria-label={`More ${label}`}
        disabled={atEnd(bounds, shown, 1)}
        onClick={() => step(1)}
      >
        +
      </button>
    </span>
  )
}
