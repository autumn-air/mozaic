import { type ReactNode, useRef } from "react"
import { createPortal } from "react-dom"
import { useAway } from "./away.ts"
import { type Placement, usePlaced } from "./fitted.ts"
import { useMenuKeys } from "./menuKeys.ts"

type Props = {
  label: string
  className: string
  placed: Placement
  keeps?: string
  id?: string
  focused?: boolean
  onBack?: () => void
  onClose: () => void
  children: ReactNode
}

export function MenuBox({ label, className, placed, keeps, id, focused, onBack, onClose, children }: Props) {
  const box = useRef<HTMLDivElement>(null)
  useMenuKeys(box, onClose, { focused, onBack })
  useAway(box, onClose, keeps === undefined ? ".floating-menu" : `.floating-menu, ${keeps}`)
  const style = usePlaced(box, placed)
  const menu = (
    <div ref={box} id={id} className={className} role="menu" aria-label={label} style={style}>
      {children}
    </div>
  )
  return "inline" in placed ? menu : createPortal(menu, document.body)
}
