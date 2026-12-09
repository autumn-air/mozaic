import { type ReactNode, useRef } from "react"
import type { Side } from "./apps.ts"
import { useTakesFocus } from "./focus.ts"
import { Overlay } from "./Overlay.tsx"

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
  useTakesFocus(box)
  return (
    <Overlay layer="popover" onDismiss={onClose} keeps={`.floating-menu, [data-popover-anchor="${CSS.escape(app)}"]`}>
      <div ref={box} className={`popover-box app-popover ${side}`} role="dialog" aria-label={title} data-about={about}>
        <h3 className="slot-title">{title}</h3>
        {children}
      </div>
    </Overlay>
  )
}
