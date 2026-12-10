import { type ReactNode, useEffectEvent, useLayoutEffect, useRef, useState } from "react"
import { createPortal } from "react-dom"
import { type Layer, overlayHost, registerOverlay } from "./overlays.ts"

type Props = {
  layer: Layer
  onDismiss: () => void
  onEscape?: () => void
  escapes?: boolean
  dismissable?: boolean
  away?: "press" | "press-wheel" | "none"
  keeps?: string
  blocking?: boolean
  scrim?: boolean
  children: ReactNode
}

export function Overlay({
  layer,
  onDismiss,
  onEscape,
  escapes,
  dismissable,
  away,
  keeps,
  blocking,
  scrim = false,
  children,
}: Props) {
  const [opener] = useState(() => document.activeElement)
  const frame = useRef<HTMLDivElement>(null)
  const dismiss = useEffectEvent(onDismiss)
  const leave = useEffectEvent(() => (onEscape ?? onDismiss)())
  useLayoutEffect(() => {
    const element = frame.current
    if (!element) return
    return registerOverlay({
      layer,
      element,
      opener,
      dismiss,
      escape: leave,
      escapes,
      dismissable,
      away,
      keeps,
      blocking,
    })
  }, [layer, opener, escapes, dismissable, away, keeps, blocking])
  return createPortal(
    <div ref={frame} className="overlay">
      {scrim ? (
        <div className="scrim" data-scrim>
          {children}
        </div>
      ) : (
        children
      )}
    </div>,
    overlayHost(),
  )
}
