import { useEffect, useId, useRef } from "react"
import { createPortal } from "react-dom"
import { CANCEL, type ShownAlert, useShownAlert } from "./alerts.ts"
import { useInertBehind, useReturnsFocus, useTakesFocus } from "./focus.ts"
import { useClosesFirst } from "./menu.ts"

export function AlertHost() {
  const alert = useShownAlert()
  return alert ? <AlertBox alert={alert} /> : null
}

function AlertBox({ alert }: { alert: ShownAlert }) {
  const box = useRef<HTMLDivElement>(null)
  const id = useId()
  const cancel = () => alert.answer(alert.choices.find((choice) => choice.cancels)?.value ?? CANCEL)
  useClosesFirst(cancel)
  useReturnsFocus()
  useTakesFocus(box)
  useInertBehind(box)

  useEffect(() => {
    const escaped = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return
      event.preventDefault()
      cancel()
    }
    addEventListener("keydown", escaped)
    return () => removeEventListener("keydown", escaped)
  })

  return createPortal(
    <div className="scrim">
      <div
        ref={box}
        className="alert"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby={`${id}-title`}
        aria-describedby={alert.detail === null ? undefined : `${id}-detail`}
      >
        <h3 id={`${id}-title`}>{alert.title}</h3>
        {alert.detail !== null && <p id={`${id}-detail`}>{alert.detail}</p>}
        <div className="alert-choices">
          {alert.choices.map((choice) => (
            <button
              key={choice.value}
              type="button"
              className={choice.cancels ? "btn" : "btn primary"}
              data-start={choice.cancels || undefined}
              onClick={() => alert.answer(choice.value)}
            >
              {choice.label}
            </button>
          ))}
        </div>
      </div>
    </div>,
    document.body,
  )
}
