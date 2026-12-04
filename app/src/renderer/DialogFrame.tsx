import { type ReactNode, useEffect, useRef } from "react"
import { createPortal } from "react-dom"
import { useAway } from "./away.ts"
import { useInertBehind, useReturnsFocus, useTakesFocus } from "./focus.ts"
import { useClosesFirst } from "./menu.ts"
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
  useAway(box, onClose)
  useClosesFirst(onClose)
  useReturnsFocus()
  useTakesFocus(box)
  useInertBehind(box)

  useEffect(() => {
    const closing = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose()
    }
    addEventListener("keydown", closing)
    return () => removeEventListener("keydown", closing)
  }, [onClose])

  return createPortal(
    <div className="scrim">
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
            <button type="button" className="btn sm" data-done onClick={onClose}>
              Done
            </button>
          </div>
          <span className="hint">{hint}</span>
        </div>
        {children}
        {problem && <Problem text={problem} />}
      </div>
    </div>,
    document.body,
  )
}
