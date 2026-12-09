import { useId, useRef } from "react"
import { CANCEL, type ShownAlert, useShownAlert } from "./alerts.ts"
import { useTakesFocus } from "./focus.ts"
import { Button } from "./kit/Button.tsx"
import { Overlay } from "./Overlay.tsx"

export function AlertHost() {
  const alert = useShownAlert()
  return alert ? <AlertBox alert={alert} /> : null
}

function AlertBox({ alert }: { alert: ShownAlert }) {
  const box = useRef<HTMLDivElement>(null)
  const id = useId()
  const cancel = () => alert.answer(alert.choices.find((choice) => choice.cancels)?.value ?? CANCEL)
  useTakesFocus(box)

  return (
    <Overlay layer="alert" scrim away="none" onDismiss={cancel}>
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
            <Button
              key={choice.value}
              emphasis={choice.cancels ? "secondary" : "primary"}
              data-start={choice.cancels || undefined}
              onClick={() => alert.answer(choice.value)}
            >
              {choice.label}
            </Button>
          ))}
        </div>
      </div>
    </Overlay>
  )
}
