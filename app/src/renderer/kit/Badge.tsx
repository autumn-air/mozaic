import type { CSSProperties, HTMLAttributes, ReactNode } from "react"
import type { Badge as BadgeRecord, Tone } from "../../generated/mozaic_ui.ts"
import { tip } from "./tip.ts"

type Props = Omit<HTMLAttributes<HTMLSpanElement>, "color"> & {
  text: string
  tone?: Tone | null
  color?: string | null
  icon?: ReactNode
  solid?: boolean
}

const colored = (tone: Tone | null, color: string | null) =>
  tone === null && color !== null ? ({ "--c": `var(--${color})` } as CSSProperties) : undefined

export function Badge({ text, tone = null, color = null, icon, solid = false, className, ...rest }: Props) {
  return (
    <span
      className={["kit-badge", solid && "solid", tone, className].filter(Boolean).join(" ")}
      style={colored(tone, color)}
      {...tip(text)}
      {...rest}
    >
      {icon !== undefined && (
        <span className="kit-badge-icon" aria-hidden="true">
          {icon}
        </span>
      )}
      {text}
    </span>
  )
}

export const badgesOf = (badges: readonly BadgeRecord[]) =>
  badges.map((badge) => {
    const [shown = "", ...more] = badge.text.split("\n")
    return (
      <Badge
        key={`${badge.text}/${badge.tone}/${badge.color}`}
        text={shown}
        tone={badge.tone}
        color={badge.color}
        {...(more.length > 0 ? tip(more.join(" ")) : {})}
      />
    )
  })
