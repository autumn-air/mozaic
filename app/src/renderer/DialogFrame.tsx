import { type ReactNode, useRef } from "react"
import { useTakesFocus } from "./focus.ts"
import { Button } from "./kit/Button.tsx"
import { Overlay } from "./Overlay.tsx"
import { Problem } from "./Problem.tsx"

type FrameProps = {
  title: string
  hint: string
  problem?: string
  wide?: boolean
  onClose: () => void
  children: ReactNode
}

export function DialogFrame({ title, hint, problem, wide = false, onClose, children }: FrameProps) {
  const box = useRef<HTMLDivElement>(null)
  useTakesFocus(box)

  return (
    <Overlay layer="modal" scrim onDismiss={onClose}>
      <div
        ref={box}
        className={wide ? "settings-dialog settings-screen" : "settings-dialog"}
        role="dialog"
        aria-modal="true"
        aria-label={title}
      >
        <div className="settings-head">
          <div className="dialog-title">
            <h3>{title}</h3>
            <Button size="small" data-done onClick={onClose}>
              Done
            </Button>
          </div>
          <span className="hint">{hint}</span>
        </div>
        {children}
        {problem && <Problem text={problem} />}
      </div>
    </Overlay>
  )
}
