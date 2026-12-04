import { type ReactNode, useEffect, useRef } from "react"
import { createPortal } from "react-dom"
import type { Side } from "./apps.ts"
import { useAway } from "./away.ts"
import { useReturnsFocus, useTakesFocus } from "./focus.ts"

type Props = {
  app: string
  title: string
  about: string | undefined
  side: Side
  onClose: () => void
  children: ReactNode
}

export const popoverAnchor = (app: string) => ({ "data-popover-anchor": app })

export function AppPopover({ app, title, about, side, onClose, children }: Props) {
  const box = useRef<HTMLDivElement>(null)
  useAway(box, onClose, `.floating-menu, [data-popover-anchor="${CSS.escape(app)}"]`)
  useReturnsFocus()
  useTakesFocus(box)
  useEffect(() => {
    const closing = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose()
    }
    addEventListener("keydown", closing)
    return () => removeEventListener("keydown", closing)
  }, [onClose])
  return createPortal(
    <div ref={box} className={`popover-box app-popover ${side}`} role="dialog" aria-label={title} data-about={about}>
      <h3 className="slot-title">{title}</h3>
      {children}
    </div>,
    document.body,
  )
}
