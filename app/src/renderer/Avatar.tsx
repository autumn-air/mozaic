import type { CSSProperties } from "react"
import { initials, personColor } from "./board.ts"
import { tip } from "./kit/tip.ts"

type Props = { name: string; size?: number; color?: string | null; group?: boolean }

export function Avatar({ name, size = 20, color = null, group = false }: Props) {
  return (
    <span
      className={group ? "kit-avatar group" : "kit-avatar"}
      aria-hidden="true"
      {...tip(name)}
      style={{ "--c": `var(--${color ?? personColor(name)})`, "--size": `${size}px` } as CSSProperties}
    >
      {initials(name)}
    </span>
  )
}
