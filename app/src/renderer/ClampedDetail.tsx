import { type CSSProperties, type ReactNode, useLayoutEffect, useRef, useState } from "react"
import { tip } from "./kit/tip.ts"

export const clampStyle = (lines: number | null | undefined, open: boolean): CSSProperties | undefined =>
  lines && !open ? ({ "--detail-lines": lines } as CSSProperties) : undefined

type Props = { readonly text: string; readonly lines: number | null; readonly after?: ReactNode }

export function ClampedDetail({ text, lines, after }: Props) {
  const [open, setOpen] = useState(false)
  const [cut, setCut] = useState(false)
  const span = useRef<HTMLSpanElement>(null)
  useLayoutEffect(() => {
    const node = span.current
    if (node && lines && !open) setCut(node.scrollHeight > node.clientHeight)
  }, [lines, open])
  if (!lines) {
    return (
      <span className="hint" {...tip(text)}>
        {text}
      </span>
    )
  }
  return (
    <span className="clamped-detail">
      <span ref={span} className="hint" data-clamped={open ? undefined : ""} style={clampStyle(lines, open)}>
        {text}
      </span>
      {(cut || open || after) && (
        <span className="clamped-foot">
          {(cut || open) && (
            <button type="button" className="clamped-more" aria-expanded={open} onClick={() => setOpen(!open)}>
              {open ? "Less" : "More"}
            </button>
          )}
          {after}
        </span>
      )}
    </span>
  )
}
