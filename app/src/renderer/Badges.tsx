import type { CSSProperties } from "react"
import type { Badge } from "../generated/mozaic_ui.ts"
import { tip } from "./kit/tip.ts"

export function BadgeView({
  badge: { text, tone, color },
  className = "kit-badge",
}: {
  badge: Badge
  className?: string
}) {
  return (
    <span
      className={tone === null ? className : `${className} ${tone}`}
      style={tone === null && color !== null ? ({ "--c": `var(--${color})` } as CSSProperties) : undefined}
      {...tip(text)}
    >
      {text}
    </span>
  )
}

export const badgesOf = (badges: readonly Badge[]) =>
  badges.map((badge) => <BadgeView key={`${badge.text}/${badge.tone}/${badge.color}`} badge={badge} />)
