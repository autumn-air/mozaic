import { type ReactNode, type RefObject, useEffect, useRef, useState } from "react"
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

const HEADING = ".kit-section-title"

const useRepeated = (box: RefObject<HTMLDivElement | null>, title: string) => {
  const [repeated, setRepeated] = useState(false)
  useEffect(() => {
    const element = box.current
    if (!element) return
    const look = () => setRepeated(element.querySelector(HEADING)?.textContent === title)
    look()
    const watching = new MutationObserver(look)
    watching.observe(element, { childList: true, subtree: true, characterData: true })
    return () => watching.disconnect()
  }, [box, title])
  return repeated
}

export function AppPopover({ app, title, about, side, onClose, children }: Props) {
  const box = useRef<HTMLDivElement>(null)
  useTakesFocus(box)
  const repeated = useRepeated(box, title)
  return (
    <Overlay layer="popover" onDismiss={onClose} keeps={`[data-popover-anchor="${CSS.escape(app)}"]`}>
      <div ref={box} className={`popover-box app-popover ${side}`} role="dialog" aria-label={title} data-about={about}>
        <h3 className="slot-title" hidden={repeated}>
          {title}
        </h3>
        {children}
      </div>
    </Overlay>
  )
}
